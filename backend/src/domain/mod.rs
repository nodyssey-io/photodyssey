//! Domain types. No input or output happens here.

mod account;
mod camera;
mod capture_date;
mod display;
mod folder;
mod media;
mod names;
mod preferences;
mod refs;
mod share;

use std::sync::Arc;

use jiff::Timestamp;

pub use account::{
    Account, AccountIdentifier, DisplayName, InvalidAccountField, MINIMUM_PASSWORD_LENGTH,
    PasswordTooShort, Username, check_new_password,
};
pub use camera::camera_name;
pub use capture_date::{DateChange, VideoDateSources, photo_capture_date, video_capture_date};
pub use display::{Grouping, SortOrder};
pub use folder::Folder;
pub use media::{
    CaptureDate, DateFilter, DateRange, Exposure, FailureReason, MAXIMUM_RATING, MediaDetail,
    MediaIdentifier, MediaKind, MediaSummary, MonthKey, OperationIdentifier, RefIdentifier,
    RefNumber, ShareLinkIdentifier, SourceDirectoryIdentifier, image_version,
};
pub use names::{
    InvalidText, MAXIMUM_NAME_LENGTH, MAXIMUM_TEXT_LENGTH, MAXIMUM_TYPE_NAME_LENGTH,
    cleaned_ref_name, fold, name_key, ref_name, ref_type_name, typed_text,
};
pub use preferences::{
    FirstDayOfWeek, InvalidRegionalFormat, Language, Preferences, RegionalFormat,
};
pub use refs::{Catalog, RefNode, RefType, RefTypeNames, Resolution, Segment};
pub use share::{CAMERA_REF_TYPES, ShareOptions};

/// Source of the current instant, replaceable so that expiry can be tested.
pub type Clock = Arc<dyn Fn() -> Timestamp + Send + Sync>;

#[must_use]
pub fn system_clock() -> Clock {
    Arc::new(Timestamp::now)
}
