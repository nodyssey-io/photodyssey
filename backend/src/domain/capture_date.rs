//! When a photo or a video was taken (section 3.6 of the architecture).

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{Offset, TimeZone};

use super::CaptureDate;

/// No time zone is farther from UTC.
const MAXIMUM_ZONE_SECONDS: i64 = 14 * 3600;
/// How close a difference must be to a whole quarter of an hour to be read as an offset.
const OFFSET_TOLERANCE_SECONDS: i64 = 120;
const QUARTER_HOUR_SECONDS: i64 = 900;

/// Reads `2026:07:14 09:30:00`, with optional fraction and offset, as metadata tools write it.
/// Zero and absurd dates count as absent.
fn parse(text: &str) -> Option<(DateTime, Option<i32>)> {
    let text = text.trim();
    let number = |range: std::ops::Range<usize>| -> Option<i16> {
        let part = text.get(range)?;
        part.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let small = |start: usize| number(start..start + 2).and_then(|value| i8::try_from(value).ok());
    let date = DateTime::new(
        number(0..4)?,
        small(5)?,
        small(8)?,
        small(11)?,
        small(14)?,
        small(17).unwrap_or(0),
        0,
    )
    .ok()?;
    let latest_year = Timestamp::now().to_zoned_datetime(TimeZone::UTC).year() + 1;
    if date.year() < 1900 || date.year() > latest_year {
        return None;
    }
    // Default values of clocks that were never set.
    let midnight = date.hour() == 0 && date.minute() == 0 && date.second() == 0;
    if midnight && date.month() == 1 && date.day() == 1 && [1904, 1970, 1980].contains(&date.year())
    {
        return None;
    }
    Some((date, text.get(19..).and_then(offset_in)))
}

/// Minutes of `+02:00` or `Z`, possibly after fractions of a second.
fn offset_in(text: &str) -> Option<i32> {
    let text = text.trim_start_matches(|character: char| {
        character == '.' || character.is_ascii_digit() || character == ' '
    });
    if text.starts_with('Z') {
        return Some(0);
    }
    let sign = match text.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let hours: i32 = text.get(1..3)?.parse().ok()?;
    let minutes: i32 = text.get(4..6)?.parse().ok()?;
    let total = hours * 60 + minutes;
    (total <= 14 * 60).then_some(sign * total)
}

fn formatted(date: DateTime) -> String {
    format!("{}", date.strftime("%Y-%m-%dT%H:%M:%S"))
}

/// The first usable date among `candidates`, each with the offset recorded beside it.
#[must_use]
pub fn photo_capture_date(candidates: &[(Option<&str>, Option<&str>)]) -> CaptureDate {
    candidates
        .iter()
        .find_map(|(date, offset)| {
            let (date, embedded) = parse((*date)?)?;
            Some(CaptureDate {
                local: Some(formatted(date)),
                offset_minutes: offset.and_then(offset_in).or(embedded),
                uncertain: false,
            })
        })
        .unwrap_or_default()
}

/// What a video tells about its date.
#[derive(Debug, Default, Clone, Copy)]
pub struct VideoDateSources<'a> {
    /// Local time with its offset, as Sony and Apple record it.
    pub local_with_offset: Option<&'a str>,
    /// The date of the container, in UTC without saying so.
    pub universal: Option<&'a str>,
    pub file_name: &'a str,
}

/// `VID_20261116_122126.mp4` or `2026-11-16_12-21-26.mov`.
fn date_in_name(name: &str) -> Option<DateTime> {
    let bytes = name.as_bytes();
    (0..bytes.len()).find_map(|start| {
        if start > 0 && bytes[start - 1].is_ascii_digit() {
            return None;
        }
        let mut digits = String::with_capacity(14);
        let mut position = start;
        // Year, month, day, hour, minute, second, each possibly preceded by one separator.
        for (index, length) in [4, 2, 2, 2, 2, 2].into_iter().enumerate() {
            if index > 0 && matches!(bytes.get(position), Some(b'-' | b'_' | b'.' | b' ')) {
                position += 1;
            }
            let part = bytes.get(position..position + length)?;
            if !part.iter().all(u8::is_ascii_digit) {
                return None;
            }
            digits.push_str(std::str::from_utf8(part).ok()?);
            position += length;
        }
        let text = format!(
            "{}:{}:{} {}:{}:{}",
            &digits[..4],
            &digits[4..6],
            &digits[6..8],
            &digits[8..10],
            &digits[10..12],
            &digits[12..14]
        );
        parse(&text).map(|(date, _)| date)
    })
}

#[must_use]
pub fn video_capture_date(sources: VideoDateSources<'_>, server_zone: &TimeZone) -> CaptureDate {
    if let Some((date, Some(offset))) = sources.local_with_offset.and_then(parse) {
        return CaptureDate {
            local: Some(formatted(date)),
            offset_minutes: Some(offset),
            uncertain: false,
        };
    }
    let Some(universal) = sources
        .universal
        .and_then(parse)
        .and_then(|(date, _)| Offset::UTC.to_timestamp(date).ok())
    else {
        return CaptureDate::default();
    };
    if let Some(local) = date_in_name(sources.file_name)
        && let Ok(as_universal) = Offset::UTC.to_timestamp(local)
    {
        let difference = as_universal.as_second() - universal.as_second();
        if difference.abs() <= MAXIMUM_ZONE_SECONDS {
            let quarters = (difference + QUARTER_HOUR_SECONDS / 2).div_euclid(QUARTER_HOUR_SECONDS);
            let remainder = difference - quarters * QUARTER_HOUR_SECONDS;
            return CaptureDate {
                local: Some(formatted(local)),
                offset_minutes: (remainder.abs() <= OFFSET_TOLERANCE_SECONDS)
                    .then(|| i32::try_from(quarters * 15).ok())
                    .flatten(),
                uncertain: false,
            };
        }
    }
    let offset = server_zone.to_offset(universal);
    CaptureDate {
        local: Some(formatted(offset.to_datetime(universal))),
        offset_minutes: Some(offset.seconds() / 60),
        uncertain: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(local: Option<&str>, universal: Option<&str>, name: &str) -> CaptureDate {
        video_capture_date(
            VideoDateSources {
                local_with_offset: local,
                universal,
                file_name: name,
            },
            &TimeZone::fixed(jiff::tz::offset(5)),
        )
    }

    fn date(local: &str, offset: Option<i32>, uncertain: bool) -> CaptureDate {
        CaptureDate {
            local: Some(local.to_owned()),
            offset_minutes: offset,
            uncertain,
        }
    }

    #[test]
    fn zero_and_absurd_dates_are_absent() {
        for text in [
            "0000:00:00 00:00:00",
            "1970:01:01 00:00:00",
            "1904:01:01 00:00:00",
            "1789:07:14 10:00:00",
            "2999:01:01 10:00:00",
            "2026:13:01 10:00:00",
            "    :  :     :  :  ",
            "",
        ] {
            assert_eq!(
                photo_capture_date(&[(Some(text), None)]),
                CaptureDate::default(),
                "{text}"
            );
        }
        let second = photo_capture_date(&[
            (Some("0000:00:00 00:00:00"), None),
            (Some("2026:07:14 09:30:00.250"), Some("+02:00")),
        ]);
        assert_eq!(second, date("2026-07-14T09:30:00", Some(120), false));
    }

    #[test]
    fn a_video_uses_the_recorded_local_time() {
        let result = video(
            Some("2026:11:01 08:33:53-03:30"),
            Some("2026:11:01 12:03:53"),
            "x.mp4",
        );
        assert_eq!(result, date("2026-11-01T08:33:53", Some(-210), false));
    }

    #[test]
    fn a_video_name_that_agrees_with_the_universal_time_gives_the_local_time() {
        let result = video(None, Some("2026:11:16 11:21:27"), "VID_20261116_122126.mp4");
        assert_eq!(result, date("2026-11-16T12:21:26", Some(60), false));
        // A long recording: the difference is no time zone, but the name still agrees.
        let result = video(None, Some("2026:11:16 11:31:00"), "VID_20261116_122126.mp4");
        assert_eq!(result, date("2026-11-16T12:21:26", None, false));
    }

    #[test]
    fn otherwise_the_server_zone_is_assumed_and_the_date_is_uncertain() {
        for name in ["C0683.MP4", "VID_20261110_122126.mp4"] {
            let result = video(None, Some("2026:11:16 11:21:27"), name);
            assert_eq!(
                result,
                date("2026-11-16T16:21:27", Some(300), true),
                "{name}"
            );
        }
        assert_eq!(
            video(None, Some("0000:00:00 00:00:00"), "VID_20261116_122126.mp4"),
            CaptureDate::default()
        );
    }
}
