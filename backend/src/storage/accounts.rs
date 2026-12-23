use jiff::Timestamp;

use super::{Database, StorageError};
use crate::domain::{
    Account, AccountIdentifier, DisplayName, FirstDayOfWeek, Language, Preferences, RegionalFormat,
    Username,
};

const PASSWORD_PROVIDER: &str = "password";

pub struct NewAccount<'a> {
    pub identifier: AccountIdentifier,
    pub username: &'a Username,
    pub display_name: &'a DisplayName,
    pub password_hash: &'a str,
    pub created_at: Timestamp,
}

pub struct PasswordCredential {
    pub subject: String,
    pub password_hash: String,
}

impl Database {
    /// Creates an account together with its password identity, whose subject is the account.
    pub async fn create_account(&self, account: &NewAccount<'_>) -> Result<(), StorageError> {
        let identifier = account.identifier.to_string();
        let username = account.username.as_str();
        let username_key = account.username.key();
        let display_name = account.display_name.as_str();
        let created_at = account.created_at.as_second();

        let mut transaction = self.pool.begin().await?;
        sqlx::query!(
            "INSERT INTO accounts (identifier, username, username_key, display_name, created_at)
             VALUES (?, ?, ?, ?, ?)",
            identifier,
            username,
            username_key,
            display_name,
            created_at,
        )
        .execute(&mut *transaction)
        .await
        .map_err(|error| match &error {
            sqlx::Error::Database(cause) if cause.is_unique_violation() => {
                StorageError::UsernameTaken
            }
            _ => StorageError::Database(error),
        })?;
        sqlx::query!(
            "INSERT INTO account_identities (provider, subject, account_identifier, password_hash)
             VALUES (?, ?, ?, ?)",
            PASSWORD_PROVIDER,
            identifier,
            identifier,
            account.password_hash,
        )
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    pub async fn find_account_identifier(
        &self,
        username: &str,
    ) -> Result<Option<AccountIdentifier>, StorageError> {
        let username_key = Username::key_of(username);
        let row = sqlx::query!(
            r#"SELECT identifier AS "identifier!" FROM accounts WHERE username_key = ?"#,
            username_key,
        )
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| parse_identifier(&row.identifier)).transpose()
    }

    pub async fn find_account_by_identity(
        &self,
        provider: &str,
        subject: &str,
    ) -> Result<Option<AccountIdentifier>, StorageError> {
        let row = sqlx::query!(
            r#"SELECT account_identifier AS "account_identifier!" FROM account_identities
               WHERE provider = ? AND subject = ?"#,
            provider,
            subject,
        )
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| parse_identifier(&row.account_identifier))
            .transpose()
    }

    pub async fn find_password_credential_by_username(
        &self,
        username: &str,
    ) -> Result<Option<PasswordCredential>, StorageError> {
        let username_key = Username::key_of(username);
        let row = sqlx::query!(
            r#"SELECT account_identities.subject AS "subject!",
                      account_identities.password_hash AS "password_hash!"
               FROM accounts
               JOIN account_identities
                 ON account_identities.account_identifier = accounts.identifier
               WHERE accounts.username_key = ?
                 AND account_identities.provider = ?
                 AND account_identities.password_hash IS NOT NULL"#,
            username_key,
            PASSWORD_PROVIDER,
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| PasswordCredential {
            subject: row.subject,
            password_hash: row.password_hash,
        }))
    }

    pub async fn find_password_hash(
        &self,
        account: AccountIdentifier,
    ) -> Result<Option<String>, StorageError> {
        let identifier = account.to_string();
        let row = sqlx::query!(
            r#"SELECT password_hash AS "password_hash!" FROM account_identities
               WHERE account_identifier = ? AND provider = ? AND password_hash IS NOT NULL"#,
            identifier,
            PASSWORD_PROVIDER,
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| row.password_hash))
    }

    /// Sets the password of an account and ends its sessions, except `kept_session`.
    pub async fn replace_password(
        &self,
        account: AccountIdentifier,
        password_hash: &str,
        kept_session: Option<&[u8]>,
    ) -> Result<(), StorageError> {
        let identifier = account.to_string();
        let mut transaction = self.pool.begin().await?;
        let updated = sqlx::query!(
            "UPDATE account_identities SET password_hash = ?
             WHERE account_identifier = ? AND provider = ?",
            password_hash,
            identifier,
            PASSWORD_PROVIDER,
        )
        .execute(&mut *transaction)
        .await?;
        if updated.rows_affected() == 0 {
            sqlx::query!(
                "INSERT INTO account_identities
                 (provider, subject, account_identifier, password_hash) VALUES (?, ?, ?, ?)",
                PASSWORD_PROVIDER,
                identifier,
                identifier,
                password_hash,
            )
            .execute(&mut *transaction)
            .await?;
        }
        sqlx::query!(
            "DELETE FROM sessions WHERE account_identifier = ? AND token_hash IS NOT ?",
            identifier,
            kept_session,
        )
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    pub async fn find_account(
        &self,
        account: AccountIdentifier,
    ) -> Result<Option<Account>, StorageError> {
        let identifier = account.to_string();
        let Some(row) = sqlx::query!(
            r#"SELECT username, display_name, language, regional_format, first_day_of_week
               FROM accounts WHERE identifier = ?"#,
            identifier,
        )
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };
        let language = row
            .language
            .map(|code| Language::from_code(&code).ok_or(StorageError::Corrupted("language")))
            .transpose()?;
        let regional_format = row
            .regional_format
            .map(|tag| {
                RegionalFormat::new(&tag).map_err(|_| StorageError::Corrupted("regional format"))
            })
            .transpose()?;
        let first_day_of_week = row
            .first_day_of_week
            .map(|name| {
                FirstDayOfWeek::from_name(&name)
                    .ok_or(StorageError::Corrupted("first day of the week"))
            })
            .transpose()?;
        Ok(Some(Account {
            identifier: account,
            username: row.username,
            display_name: row.display_name,
            preferences: Preferences {
                language,
                regional_format,
                first_day_of_week,
            },
        }))
    }

    pub async fn update_preferences(
        &self,
        account: AccountIdentifier,
        preferences: &Preferences,
    ) -> Result<(), StorageError> {
        let identifier = account.to_string();
        let language = preferences.language.map(Language::code);
        let regional_format = preferences
            .regional_format
            .as_ref()
            .map(RegionalFormat::as_str);
        let first_day_of_week = preferences.first_day_of_week.map(FirstDayOfWeek::name);
        sqlx::query!(
            "UPDATE accounts SET language = ?, regional_format = ?, first_day_of_week = ?
             WHERE identifier = ?",
            language,
            regional_format,
            first_day_of_week,
            identifier,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

fn parse_identifier(text: &str) -> Result<AccountIdentifier, StorageError> {
    AccountIdentifier::parse(text).ok_or(StorageError::Corrupted("account identifier"))
}
