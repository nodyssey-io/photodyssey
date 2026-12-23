use std::fmt;

use uuid::Uuid;

use super::Preferences;

pub const MINIMUM_PASSWORD_LENGTH: usize = 12;
const MAXIMUM_USERNAME_LENGTH: usize = 64;
const MAXIMUM_DISPLAY_NAME_LENGTH: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountIdentifier(Uuid);

impl AccountIdentifier {
    #[must_use]
    pub fn random() -> Self {
        Self(Uuid::new_v4())
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Uuid::parse_str(text).ok().map(Self)
    }
}

impl fmt::Display for AccountIdentifier {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum InvalidAccountField {
    #[error("the username must have 1 to {MAXIMUM_USERNAME_LENGTH} characters and no space")]
    Username,
    #[error("the display name must have 1 to {MAXIMUM_DISPLAY_NAME_LENGTH} characters")]
    DisplayName,
}

/// A valid username. Two usernames that differ only by case are the same one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Username(String);

impl Username {
    pub fn new(text: &str) -> Result<Self, InvalidAccountField> {
        let length = text.chars().count();
        if length == 0
            || length > MAXIMUM_USERNAME_LENGTH
            || text.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(InvalidAccountField::Username);
        }
        Ok(Self(text.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The form under which the username is unique.
    #[must_use]
    pub fn key_of(text: &str) -> String {
        text.to_lowercase()
    }

    #[must_use]
    pub fn key(&self) -> String {
        Self::key_of(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayName(String);

impl DisplayName {
    pub fn new(text: &str) -> Result<Self, InvalidAccountField> {
        let text = text.trim();
        let length = text.chars().count();
        if length == 0 || length > MAXIMUM_DISPLAY_NAME_LENGTH || text.chars().any(char::is_control)
        {
            return Err(InvalidAccountField::DisplayName);
        }
        Ok(Self(text.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone)]
pub struct Account {
    pub identifier: AccountIdentifier,
    pub username: String,
    pub display_name: String,
    pub preferences: Preferences,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("the password must have at least {MINIMUM_PASSWORD_LENGTH} characters")]
pub struct PasswordTooShort;

pub fn check_new_password(password: &str) -> Result<(), PasswordTooShort> {
    if password.chars().count() < MINIMUM_PASSWORD_LENGTH {
        return Err(PasswordTooShort);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_are_compared_ignoring_case() {
        let username = Username::new("Éloïse").unwrap();
        assert_eq!(username.key(), Username::key_of("éLOÏSE"));
    }

    #[test]
    fn invalid_names_are_refused() {
        assert!(Username::new("").is_err());
        assert!(Username::new("two words").is_err());
        assert!(Username::new(&"a".repeat(65)).is_err());
        assert!(DisplayName::new("   ").is_err());
        assert_eq!(DisplayName::new(" Ada ").unwrap().as_str(), "Ada");
    }

    #[test]
    fn password_length_counts_characters() {
        assert!(check_new_password(&"é".repeat(11)).is_err());
        assert!(check_new_password(&"é".repeat(12)).is_ok());
    }
}
