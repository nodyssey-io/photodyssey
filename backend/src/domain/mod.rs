//! Domain types. No input or output happens here.

mod account;
mod camera;
mod capture_date;
mod media;
mod preferences;

use std::sync::Arc;

use jiff::Timestamp;

pub use account::{
    Account, AccountIdentifier, DisplayName, InvalidAccountField, MINIMUM_PASSWORD_LENGTH,
    PasswordTooShort, Username, check_new_password,
};
pub use camera::camera_name;
pub use capture_date::{VideoDateSources, photo_capture_date, video_capture_date};
pub use media::{
    CaptureDate, DateFilter, DateRange, Exposure, FailureReason, MediaDetail, MediaIdentifier,
    MediaKind, MediaSummary, MonthKey, SourceDirectoryIdentifier, image_version,
};
pub use preferences::{
    FirstDayOfWeek, InvalidRegionalFormat, Language, Preferences, RegionalFormat,
};

/// Source of the current instant, replaceable so that expiry can be tested.
pub type Clock = Arc<dyn Fn() -> Timestamp + Send + Sync>;

#[must_use]
pub fn system_clock() -> Clock {
    Arc::new(Timestamp::now)
}
