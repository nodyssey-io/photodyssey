//! Errors, as RFC 9457 problem details.

use std::any::Any;

use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, Request};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;
use utoipa::ToSchema;

use crate::authentication::AuthenticationError;
use crate::services::{AccountError, AnnotationError, LibraryError, SharingError};
use crate::storage::StorageError;
use crate::visibility::GuestError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProblemCode {
    MalformedRequest,
    AuthenticationRequired,
    InvalidCredentials,
    OriginNotAllowed,
    InvalidCurrentPassword,
    NotFound,
    InvalidPreferences,
    PasswordTooShort,
    TooManyAttempts,
    PathNotAllowed,
    DirectoryNotFound,
    SourceDirectoryOverlaps,
    ImageNotAvailable,
    OriginalMissing,
    RefTypeExists,
    RefTypeInUse,
    RefExists,
    RevisionConflict,
    RefCycle,
    InvalidName,
    TextTooLong,
    OperationAlreadyUndone,
    ShareNotAvailable,
    ShareSessionRequired,
    InvalidExpiry,
    InternalError,
}

impl ProblemCode {
    fn status(self) -> StatusCode {
        match self {
            Self::MalformedRequest => StatusCode::BAD_REQUEST,
            Self::AuthenticationRequired
            | Self::InvalidCredentials
            | Self::ShareSessionRequired => StatusCode::UNAUTHORIZED,
            Self::OriginNotAllowed | Self::InvalidCurrentPassword | Self::PathNotAllowed => {
                StatusCode::FORBIDDEN
            }
            Self::NotFound
            | Self::DirectoryNotFound
            | Self::ImageNotAvailable
            | Self::OriginalMissing
            | Self::ShareNotAvailable => StatusCode::NOT_FOUND,
            Self::SourceDirectoryOverlaps
            | Self::RefTypeExists
            | Self::RefTypeInUse
            | Self::RefExists
            | Self::RevisionConflict
            | Self::OperationAlreadyUndone => StatusCode::CONFLICT,
            Self::InvalidPreferences
            | Self::PasswordTooShort
            | Self::RefCycle
            | Self::InvalidName
            | Self::TextTooLong
            | Self::InvalidExpiry => StatusCode::UNPROCESSABLE_ENTITY,
            Self::TooManyAttempts => StatusCode::TOO_MANY_REQUESTS,
            Self::InternalError => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::MalformedRequest => "The request is malformed",
            Self::AuthenticationRequired => "Authentication is required",
            Self::InvalidCredentials => "Wrong username or password",
            Self::OriginNotAllowed => "The origin of the request is not allowed",
            Self::InvalidCurrentPassword => "The current password is wrong",
            Self::NotFound => "Not found",
            Self::InvalidPreferences => "The preferences are invalid",
            Self::PasswordTooShort => "The password is too short",
            Self::TooManyAttempts => "Too many failed attempts",
            Self::PathNotAllowed => "This path is outside the allowed directories",
            Self::DirectoryNotFound => "The directory does not exist",
            Self::SourceDirectoryOverlaps => "The directory overlaps a source directory",
            Self::ImageNotAvailable => "The image is not available",
            Self::OriginalMissing => "The original file is missing",
            Self::RefTypeExists => "A ref type already has this name",
            Self::RefTypeInUse => "The ref type is in use",
            Self::RefExists => "A ref already has this name here",
            Self::RevisionConflict => "It was changed in the meantime",
            Self::RefCycle => "A ref cannot be inside itself",
            Self::InvalidName => "The name is invalid",
            Self::TextTooLong => "The text is too long",
            Self::OperationAlreadyUndone => "The operation was already undone",
            Self::ShareNotAvailable => "This share is not available",
            Self::ShareSessionRequired => "Open the share link again",
            Self::InvalidExpiry => "The expiry must be in the future",
            Self::InternalError => "Internal error",
        }
    }
}

/// Body of every error response.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    #[serde(rename = "type")]
    #[schema(example = "about:blank")]
    kind: &'static str,
    title: &'static str,
    status: u16,
    code: ProblemCode,
    #[serde(skip)]
    retry_after_seconds: Option<u64>,
}

impl Problem {
    #[must_use]
    pub fn new(code: ProblemCode) -> Self {
        Self {
            kind: "about:blank",
            title: code.title(),
            status: code.status().as_u16(),
            code,
            retry_after_seconds: None,
        }
    }

    pub(super) fn too_many_attempts(retry_after_seconds: u64) -> Self {
        Self {
            retry_after_seconds: Some(retry_after_seconds),
            ..Self::new(ProblemCode::TooManyAttempts)
        }
    }

    fn internal(error: &dyn std::error::Error) -> Self {
        tracing::error!(%error, "request failed");
        Self::new(ProblemCode::InternalError)
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let status = self.code.status();
        let body = serde_json::to_vec(&self).unwrap_or_default();
        let mut response = (
            status,
            [(header::CONTENT_TYPE, "application/problem+json")],
            body,
        )
            .into_response();
        if let Some(seconds) = self.retry_after_seconds {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        response
    }
}

impl From<ProblemCode> for Problem {
    fn from(code: ProblemCode) -> Self {
        Self::new(code)
    }
}

impl From<StorageError> for Problem {
    fn from(error: StorageError) -> Self {
        Self::internal(&error)
    }
}

impl From<AuthenticationError> for Problem {
    fn from(error: AuthenticationError) -> Self {
        match error {
            AuthenticationError::Rejected => Self::new(ProblemCode::InvalidCredentials),
            _ => Self::internal(&error),
        }
    }
}

impl From<AccountError> for Problem {
    fn from(error: AccountError) -> Self {
        match error {
            AccountError::PasswordTooShort(_) => Self::new(ProblemCode::PasswordTooShort),
            AccountError::InvalidCurrentPassword => Self::new(ProblemCode::InvalidCurrentPassword),
            _ => Self::internal(&error),
        }
    }
}

impl From<LibraryError> for Problem {
    fn from(error: LibraryError) -> Self {
        match error {
            LibraryError::NotFound => Self::new(ProblemCode::NotFound),
            LibraryError::PathNotAllowed => Self::new(ProblemCode::PathNotAllowed),
            LibraryError::DirectoryNotFound => Self::new(ProblemCode::DirectoryNotFound),
            LibraryError::Overlaps => Self::new(ProblemCode::SourceDirectoryOverlaps),
            LibraryError::ImageNotAvailable => Self::new(ProblemCode::ImageNotAvailable),
            LibraryError::OriginalMissing => Self::new(ProblemCode::OriginalMissing),
            LibraryError::Storage(_) | LibraryError::Io(_) => Self::internal(&error),
        }
    }
}

impl From<AnnotationError> for Problem {
    fn from(error: AnnotationError) -> Self {
        let code = match error {
            AnnotationError::NotFound => ProblemCode::NotFound,
            AnnotationError::Malformed => ProblemCode::MalformedRequest,
            AnnotationError::TypeExists => ProblemCode::RefTypeExists,
            AnnotationError::TypeInUse => ProblemCode::RefTypeInUse,
            AnnotationError::Exists => ProblemCode::RefExists,
            AnnotationError::RevisionConflict => ProblemCode::RevisionConflict,
            AnnotationError::Cycle => ProblemCode::RefCycle,
            AnnotationError::InvalidName => ProblemCode::InvalidName,
            AnnotationError::TextTooLong => ProblemCode::TextTooLong,
            AnnotationError::AlreadyUndone => ProblemCode::OperationAlreadyUndone,
            AnnotationError::Storage(_) => return Self::internal(&error),
        };
        Self::new(code)
    }
}

impl From<SharingError> for Problem {
    fn from(error: SharingError) -> Self {
        match error {
            SharingError::InvalidExpiry => Self::new(ProblemCode::InvalidExpiry),
            SharingError::Annotation(error) => error.into(),
            SharingError::Random => Self::internal(&error),
        }
    }
}

impl From<GuestError> for Problem {
    fn from(error: GuestError) -> Self {
        match error {
            GuestError::NotFound => Self::new(ProblemCode::NotFound),
            GuestError::Malformed => Self::new(ProblemCode::MalformedRequest),
            GuestError::Storage(_) => Self::internal(&error),
        }
    }
}

/// `axum::Json` whose rejections are problem details.
pub(super) struct JsonBody<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for JsonBody<T> {
    type Rejection = Problem;

    async fn from_request(request: Request, state: &S) -> Result<Self, Problem> {
        axum::Json::<T>::from_request(request, state)
            .await
            .map(|axum::Json(value)| Self(value))
            .map_err(|_: JsonRejection| Problem::new(ProblemCode::MalformedRequest))
    }
}

pub(super) async fn not_found() -> Problem {
    Problem::new(ProblemCode::NotFound)
}

#[allow(clippy::needless_pass_by_value)] // Signature imposed by `CatchPanicLayer`.
pub(super) fn panicked(_: Box<dyn Any + Send + 'static>) -> Response {
    tracing::error!("a request handler panicked");
    Problem::new(ProblemCode::InternalError).into_response()
}
