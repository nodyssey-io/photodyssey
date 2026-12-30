//! Photos, videos and the places where they are found.

use uuid::Uuid;

macro_rules! identifier {
    ($name:ident) => {
        /// A random identifier, which reveals neither order nor date.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name(Uuid);

        impl $name {
            #[must_use]
            pub fn random() -> Self {
                Self(Uuid::new_v4())
            }

            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                Uuid::parse_str(text).ok().map(Self)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(formatter)
            }
        }
    };
}

identifier!(MediaIdentifier);
identifier!(SourceDirectoryIdentifier);
identifier!(RefIdentifier);
identifier!(OperationIdentifier);
identifier!(ShareLinkIdentifier);

/// The number of a ref inside the database, never shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RefNumber(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Photo,
    Video,
}

impl MediaKind {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Photo => "photo",
            Self::Video => "video",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Photo, Self::Video]
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

/// Why a file could not be indexed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureReason {
    Unreadable,
    Unsupported,
    Damaged,
    Timeout,
    Internal,
}

impl FailureReason {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::Unsupported => "unsupported",
            Self::Damaged => "damaged",
            Self::Timeout => "timeout",
            Self::Internal => "internal",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::Unreadable,
            Self::Unsupported,
            Self::Damaged,
            Self::Timeout,
            Self::Internal,
        ]
        .into_iter()
        .find(|reason| reason.name() == name)
    }

    /// Whether trying again could succeed.
    #[must_use]
    pub fn is_technical(self) -> bool {
        matches!(self, Self::Unreadable | Self::Timeout | Self::Internal)
    }
}

/// A month of the timeline, or the items without a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonthKey {
    Month { year: i16, month: i8 },
    Undated,
}

/// A selection by capture date. Everything when absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DateFilter {
    All,
    /// `2026`, `2026-07` or `2026-07-14`.
    Prefix(String),
    Undated,
}

/// The bounds of the capture dates that start with `prefix`, the upper one excluded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateRange {
    pub lower: String,
    pub upper: String,
}

impl DateRange {
    fn starting_with(prefix: &str) -> Self {
        Self {
            lower: prefix.to_owned(),
            // `~` sorts after the digits, `-` and `T`.
            upper: format!("{prefix}~"),
        }
    }

    #[must_use]
    pub fn everything() -> Self {
        Self::starting_with("")
    }

    #[must_use]
    pub fn intersection(&self, other: &Self) -> Self {
        Self {
            lower: self.lower.clone().max(other.lower.clone()),
            upper: self.upper.clone().min(other.upper.clone()),
        }
    }
}

/// The most stars a photo can have.
pub const MAXIMUM_RATING: u8 = 5;

fn digits(text: &str, length: usize) -> Option<i16> {
    (text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// Checks `YYYY`, `YYYY-MM` or `YYYY-MM-DD`.
fn is_date_prefix(text: &str) -> bool {
    let mut parts = text.split('-');
    let Some(year) = parts.next().and_then(|part| digits(part, 4)) else {
        return false;
    };
    let month = parts.next().map(|part| digits(part, 2));
    let day = parts.next().map(|part| digits(part, 2));
    if parts.next().is_some() {
        return false;
    }
    let (month, day) = match (month, day) {
        (None, _) => return true,
        (Some(month), None) => (month, Some(1)),
        (Some(month), Some(day)) => (month, day),
    };
    let (Some(month), Some(day)) = (month, day) else {
        return false;
    };
    i8::try_from(month)
        .ok()
        .zip(i8::try_from(day).ok())
        .is_some_and(|(month, day)| jiff::civil::Date::new(year, month, day).is_ok())
}

impl DateFilter {
    #[must_use]
    pub fn parse(text: Option<&str>) -> Option<Self> {
        match text {
            None => Some(Self::All),
            Some("undated") => Some(Self::Undated),
            Some(text) => is_date_prefix(text).then(|| Self::Prefix(text.to_owned())),
        }
    }

    /// The dated items it selects, if any.
    #[must_use]
    pub fn range(&self) -> Option<DateRange> {
        match self {
            Self::All => Some(DateRange::everything()),
            Self::Prefix(prefix) => Some(DateRange::starting_with(prefix)),
            Self::Undated => None,
        }
    }

    #[must_use]
    pub fn includes_undated(&self) -> bool {
        !matches!(self, Self::Prefix(_))
    }
}

impl MonthKey {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if text == "undated" {
            return Some(Self::Undated);
        }
        if text.len() != 7 || !is_date_prefix(text) {
            return None;
        }
        Some(Self::Month {
            year: text[..4].parse().ok()?,
            month: text[5..].parse().ok()?,
        })
    }

    #[must_use]
    pub fn range(self) -> Option<DateRange> {
        match self {
            Self::Month { .. } => Some(DateRange::starting_with(&self.to_string())),
            Self::Undated => None,
        }
    }
}

impl std::fmt::Display for MonthKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Month { year, month } => write!(formatter, "{year:04}-{month:02}"),
            Self::Undated => formatter.write_str("undated"),
        }
    }
}

/// What the timeline shows of one item.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaSummary {
    pub identifier: MediaIdentifier,
    pub media_kind: MediaKind,
    /// Upright.
    pub width: u32,
    pub height: u32,
    pub duration_seconds: Option<f64>,
    pub captured_at_local: Option<String>,
    pub high_dynamic_range: bool,
    pub has_motion: bool,
    /// Changes with the content.
    pub image_version: String,
    pub placeholder: Option<Vec<u8>>,
}

/// Capture date and how much it can be trusted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaptureDate {
    pub local: Option<String>,
    pub offset_minutes: Option<i32>,
    pub uncertain: bool,
}

/// What the camera recorded.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Exposure {
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub exposure_time_seconds: Option<f64>,
    pub aperture: Option<f64>,
    pub sensitivity: Option<i64>,
    pub focal_length_millimetres: Option<f64>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaDetail {
    pub summary: MediaSummary,
    pub capture_offset_minutes: Option<i32>,
    pub capture_precision: Option<String>,
    pub capture_date_uncertain: bool,
    pub exposure: Exposure,
}

/// What makes the address of an image change: its content, and the version of the rules that
/// rendered it.
#[must_use]
pub fn image_version(content_hash: &[u8], rendering_version: i64) -> String {
    let prefix = &content_hash[..content_hash.len().min(8)];
    format!(
        "{}-{rendering_version}",
        data_encoding::HEXLOWER.encode(prefix)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_filters_are_checked() {
        for valid in ["2026", "2026-07", "2026-02-28", "undated"] {
            assert!(DateFilter::parse(Some(valid)).is_some(), "{valid}");
        }
        for invalid in [
            "",
            "26",
            "2026-13",
            "2026-7",
            "2026-02-29",
            "2026-07-14T10",
            "2026-07-14-1",
            "tomorrow",
        ] {
            assert!(DateFilter::parse(Some(invalid)).is_none(), "{invalid}");
        }
        assert!(MonthKey::parse("2026").is_none());
        assert_eq!(MonthKey::parse("2026-07").unwrap().to_string(), "2026-07");
    }

    #[test]
    fn a_month_outside_the_filter_selects_nothing() {
        let filter = DateFilter::parse(Some("2025")).unwrap().range().unwrap();
        let month = MonthKey::parse("2026-07").unwrap().range().unwrap();
        let range = filter.intersection(&month);
        assert!(range.lower >= range.upper);
        let day = DateFilter::parse(Some("2026-07-14"))
            .unwrap()
            .range()
            .unwrap();
        assert_eq!(day.intersection(&month), day);
    }
}
