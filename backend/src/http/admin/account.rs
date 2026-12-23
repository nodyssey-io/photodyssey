use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::super::problem::JsonBody;
use super::super::{ApplicationState, Problem, ProblemCode};
use crate::authentication::session::ActiveSession;
use crate::domain::{Account, FirstDayOfWeek, Language, Preferences, RegionalFormat};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum LanguageCode {
    Fr,
    En,
}

impl From<Language> for LanguageCode {
    fn from(language: Language) -> Self {
        match language {
            Language::French => Self::Fr,
            Language::English => Self::En,
        }
    }
}

impl From<LanguageCode> for Language {
    fn from(code: LanguageCode) -> Self {
        match code {
            LanguageCode::Fr => Self::French,
            LanguageCode::En => Self::English,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl From<FirstDayOfWeek> for Weekday {
    fn from(day: FirstDayOfWeek) -> Self {
        match day {
            FirstDayOfWeek::Monday => Self::Monday,
            FirstDayOfWeek::Tuesday => Self::Tuesday,
            FirstDayOfWeek::Wednesday => Self::Wednesday,
            FirstDayOfWeek::Thursday => Self::Thursday,
            FirstDayOfWeek::Friday => Self::Friday,
            FirstDayOfWeek::Saturday => Self::Saturday,
            FirstDayOfWeek::Sunday => Self::Sunday,
        }
    }
}

impl From<Weekday> for FirstDayOfWeek {
    fn from(day: Weekday) -> Self {
        match day {
            Weekday::Monday => Self::Monday,
            Weekday::Tuesday => Self::Tuesday,
            Weekday::Wednesday => Self::Wednesday,
            Weekday::Thursday => Self::Thursday,
            Weekday::Friday => Self::Friday,
            Weekday::Saturday => Self::Saturday,
            Weekday::Sunday => Self::Sunday,
        }
    }
}

/// `null` means "follow the browser", or the regional format for the first day of the week.
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct AccountPreferences {
    // `deserialize_with` makes the fields mandatory: a replacement must not reset by omission.
    #[serde(deserialize_with = "Option::deserialize")]
    #[schema(required = true)]
    language: Option<LanguageCode>,
    /// A BCP 47 language tag, such as `fr-FR`.
    #[serde(deserialize_with = "Option::deserialize")]
    #[schema(required = true)]
    regional_format: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    #[schema(required = true)]
    first_day_of_week: Option<Weekday>,
}

impl From<&Preferences> for AccountPreferences {
    fn from(preferences: &Preferences) -> Self {
        Self {
            language: preferences.language.map(Into::into),
            regional_format: preferences
                .regional_format
                .as_ref()
                .map(|format| format.as_str().to_owned()),
            first_day_of_week: preferences.first_day_of_week.map(Into::into),
        }
    }
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Account)]
pub(super) struct AccountView {
    #[schema(value_type = uuid::Uuid)]
    identifier: String,
    username: String,
    display_name: String,
    preferences: AccountPreferences,
}

impl From<&Account> for AccountView {
    fn from(account: &Account) -> Self {
        Self {
            identifier: account.identifier.to_string(),
            username: account.username.clone(),
            display_name: account.display_name.clone(),
            preferences: AccountPreferences::from(&account.preferences),
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct PasswordChangeRequest {
    current_password: String,
    new_password: String,
}

#[utoipa::path(
    put,
    path = "/api/admin/account/preferences",
    operation_id = "updateAccountPreferences",
    request_body = AccountPreferences,
    responses(
        (status = OK, body = AccountPreferences),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn update_account_preferences(
    State(state): State<ApplicationState>,
    Extension(session): Extension<ActiveSession>,
    // Read as any JSON first: a wrong value is `invalid_preferences`, not `malformed_request`.
    JsonBody(body): JsonBody<serde_json::Value>,
) -> Result<Json<AccountPreferences>, Problem> {
    let invalid = || Problem::new(ProblemCode::InvalidPreferences);
    let requested: AccountPreferences = serde_json::from_value(body).map_err(|_| invalid())?;
    let preferences = Preferences {
        language: requested.language.map(Into::into),
        regional_format: requested
            .regional_format
            .map(|tag| RegionalFormat::new(&tag))
            .transpose()
            .map_err(|_| invalid())?,
        first_day_of_week: requested.first_day_of_week.map(Into::into),
    };
    state
        .accounts
        .update_preferences(session.account.identifier, &preferences)
        .await?;
    Ok(Json(AccountPreferences::from(&preferences)))
}

#[utoipa::path(
    put,
    path = "/api/admin/account/password",
    operation_id = "changePassword",
    request_body = PasswordChangeRequest,
    responses(
        (status = NO_CONTENT),
        (status = BAD_REQUEST, body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, body = Problem, content_type = "application/problem+json"),
    )
)]
pub(super) async fn change_password(
    State(state): State<ApplicationState>,
    Extension(session): Extension<ActiveSession>,
    JsonBody(body): JsonBody<PasswordChangeRequest>,
) -> Result<StatusCode, Problem> {
    state
        .accounts
        .change_password(
            session.account.identifier,
            &session.token_hash,
            body.current_password,
            body.new_password,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
