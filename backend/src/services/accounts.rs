use crate::authentication::AuthenticationError;
use crate::authentication::password::PasswordHashing;
use crate::domain::{
    AccountIdentifier, Clock, DisplayName, InvalidAccountField, PasswordTooShort, Preferences,
    Username, check_new_password,
};
use crate::storage::{Database, NewAccount, StorageError};

#[derive(Debug, thiserror::Error)]
pub enum AccountError {
    #[error(transparent)]
    InvalidField(#[from] InvalidAccountField),
    #[error(transparent)]
    PasswordTooShort(#[from] PasswordTooShort),
    #[error("no account has this username")]
    UnknownUsername,
    #[error("the current password is wrong")]
    InvalidCurrentPassword,
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Authentication(#[from] AuthenticationError),
}

#[derive(Clone)]
pub struct Accounts {
    database: Database,
    hashing: PasswordHashing,
    clock: Clock,
}

impl Accounts {
    #[must_use]
    pub fn new(database: Database, hashing: PasswordHashing, clock: Clock) -> Self {
        Self {
            database,
            hashing,
            clock,
        }
    }

    pub async fn create(
        &self,
        username: &str,
        display_name: &str,
        password: String,
    ) -> Result<AccountIdentifier, AccountError> {
        let username = Username::new(username)?;
        let display_name = DisplayName::new(display_name)?;
        check_new_password(&password)?;
        let password_hash = self.hashing.hash(password).await?;
        let identifier = AccountIdentifier::random();
        self.database
            .create_account(&NewAccount {
                identifier,
                username: &username,
                display_name: &display_name,
                password_hash: &password_hash,
                created_at: (self.clock)(),
            })
            .await?;
        Ok(identifier)
    }

    /// Sets a new password without knowing the old one, and ends every session.
    pub async fn reset_password(
        &self,
        username: &str,
        new_password: String,
    ) -> Result<(), AccountError> {
        check_new_password(&new_password)?;
        let account = self
            .database
            .find_account_identifier(username)
            .await?
            .ok_or(AccountError::UnknownUsername)?;
        let password_hash = self.hashing.hash(new_password).await?;
        self.database
            .replace_password(account, &password_hash, None)
            .await?;
        Ok(())
    }

    /// Changes the password of a signed-in admin, keeping only the session in use.
    pub async fn change_password(
        &self,
        account: AccountIdentifier,
        current_session: &[u8],
        current_password: String,
        new_password: String,
    ) -> Result<(), AccountError> {
        check_new_password(&new_password)?;
        let current_hash = self.database.find_password_hash(account).await?;
        if !self.hashing.verify(current_password, current_hash).await? {
            return Err(AccountError::InvalidCurrentPassword);
        }
        let password_hash = self.hashing.hash(new_password).await?;
        self.database
            .replace_password(account, &password_hash, Some(current_session))
            .await?;
        Ok(())
    }

    pub async fn update_preferences(
        &self,
        account: AccountIdentifier,
        preferences: &Preferences,
    ) -> Result<(), AccountError> {
        self.database
            .update_preferences(account, preferences)
            .await?;
        Ok(())
    }
}
