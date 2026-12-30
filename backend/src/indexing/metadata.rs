//! What the JSON of `ExifTool` says about a file.

use jiff::tz::TimeZone;
use serde_json::Value;

use crate::domain::{
    CaptureDate, Exposure, MAXIMUM_RATING, VideoDateSources, camera_name, photo_capture_date,
    video_capture_date,
};

/// The first of `keys` that holds something, as text.
fn text<'a>(metadata: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .filter_map(|key| metadata[*key].as_str())
        .map(str::trim)
        .find(|value| !value.is_empty())
}

/// A positive number, written as `2.8`, `"24.0 mm"` or `"1/125"`.
fn number(metadata: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter()
        .find_map(|key| match &metadata[*key] {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => {
                let word = text.split_whitespace().next()?;
                match word.split_once('/') {
                    Some((above, below)) => {
                        Some(above.parse::<f64>().ok()? / below.parse::<f64>().ok()?)
                    }
                    None => word.parse().ok(),
                }
            }
            _ => None,
        })
        .filter(|value| value.is_finite() && *value > 0.0)
}

fn coordinate(metadata: &Value, key: &str, limit: f64) -> Option<f64> {
    let value = match &metadata[key] {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }?;
    (value.abs() <= limit).then_some(value)
}

#[must_use]
#[allow(clippy::float_cmp)] // Exactly zero means that nothing was recorded.
pub fn exposure(metadata: &Value) -> Exposure {
    let make = text(
        metadata,
        &[
            "IFD0:Make",
            "XML:DeviceManufacturer",
            "Keys:AndroidMake",
            "Keys:Make",
            "XMP-tiff:Make",
            "UserData:Make",
        ],
    );
    let model = text(
        metadata,
        &[
            "IFD0:Model",
            "XML:DeviceModelName",
            "Keys:AndroidModel",
            "Keys:Model",
            "XMP-tiff:Model",
            "UserData:Model",
        ],
    );
    let lens = text(
        metadata,
        &[
            "ExifIFD:LensModel",
            "XML:LensModelName",
            "XMP-exifEX:LensModel",
            "XMP-aux:Lens",
            "Composite:LensID",
            "Keys:CameraLensModel",
        ],
    )
    .filter(|lens| {
        !lens.starts_with("Unknown")
            && !lens.starts_with("0.0 mm")
            && lens.chars().any(char::is_alphanumeric)
    });
    let position = coordinate(metadata, "Composite:GPSLatitude", 90.0)
        .zip(coordinate(metadata, "Composite:GPSLongitude", 180.0))
        .filter(|(latitude, longitude)| *latitude != 0.0 || *longitude != 0.0);
    #[allow(clippy::cast_possible_truncation)] // Sensitivities are small whole numbers.
    let sensitivity = number(metadata, &["ExifIFD:ISO", "XMP-exif:ISO"]).map(|value| value as i64);
    Exposure {
        camera: camera_name(make, model),
        lens: lens.map(str::to_owned),
        exposure_time_seconds: number(metadata, &["ExifIFD:ExposureTime", "XMP-exif:ExposureTime"]),
        aperture: number(metadata, &["ExifIFD:FNumber", "XMP-exif:FNumber"]),
        sensitivity,
        focal_length_millimetres: number(
            metadata,
            &["ExifIFD:FocalLength", "XMP-exif:FocalLength"],
        ),
        latitude: position.map(|(latitude, _)| latitude),
        longitude: position.map(|(_, longitude)| longitude),
    }
}

#[must_use]
pub fn capture_date(metadata: &Value, video: bool, file_name: &str) -> CaptureDate {
    if video {
        return video_capture_date(
            VideoDateSources {
                local_with_offset: text(metadata, &["XML:CreationDateValue", "Keys:CreationDate"]),
                universal: text(
                    metadata,
                    &["QuickTime:CreateDate", "Track1:TrackCreateDate"],
                ),
                file_name,
            },
            &TimeZone::system(),
        );
    }
    let candidate = |date: &[&str], offset: &[&str]| (text(metadata, date), text(metadata, offset));
    photo_capture_date(&[
        candidate(
            &["ExifIFD:DateTimeOriginal"],
            &["ExifIFD:OffsetTimeOriginal"],
        ),
        candidate(&["XMP-exif:DateTimeOriginal"], &[]),
        candidate(&["XMP-photoshop:DateCreated"], &[]),
        candidate(&["ExifIFD:CreateDate"], &["ExifIFD:OffsetTimeDigitized"]),
        candidate(&["XMP-xmp:CreateDate"], &[]),
    ])
}

/// The stars given to a file, from 1 to 5, as `Lightroom` writes them in XMP, or as written
/// in Exif. None for no star, for a rejected file (-1) and for anything else.
///
/// The migration that added ratings reads the stored metadata by the same rules.
#[must_use]
pub fn rating(metadata: &Value) -> Option<u8> {
    let written = ["XMP-xmp:Rating", "IFD0:Rating"]
        .into_iter()
        .map(|key| &metadata[key])
        .find(|value| !value.is_null())?;
    let value = match written {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => {
            // Digits and a point only, which SQL reads in the same way.
            let text = text.trim_matches([' ', '\t', '\n', '\r']);
            text.bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.')
                .then(|| text.parse().ok())??
        }
        _ => return None,
    };
    let stars = value.round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // From 1 to 5.
    (1.0..=f64::from(MAXIMUM_RATING))
        .contains(&stars)
        .then_some(stars as u8)
}

/// The keywords as `Lightroom` writes them, in IPTC and XMP, without duplicates.
#[must_use]
pub fn keywords(metadata: &Value) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for key in ["IPTC:Keywords", "XMP-dc:Subject"] {
        let values = match &metadata[key] {
            Value::Array(values) => values.as_slice(),
            value => std::slice::from_ref(value),
        };
        for value in values {
            // A keyword that looks like a number is written as one.
            let keyword = match value {
                Value::String(text) => text.trim().to_owned(),
                Value::Number(number) => number.to_string(),
                Value::Bool(value) => value.to_string(),
                _ => continue,
            };
            if !keyword.is_empty() && !found.contains(&keyword) {
                found.push(keyword);
            }
        }
    }
    found
}

/// The length of the MP4 appended to a motion photo, as its XMP data tells.
#[must_use]
pub fn appended_video_length(metadata: &Value) -> Option<u64> {
    let in_container = metadata["XMP-GContainer:ContainerDirectory"]
        .as_array()
        .and_then(|entries| {
            entries
                .iter()
                .map(|entry| entry.get("Item").unwrap_or(entry))
                .find(|item| item["Semantic"] == "MotionPhoto")
                .and_then(|item| item["Length"].as_u64())
        });
    // The earlier format counts from the end of the file in a tag of its own.
    in_container
        .or_else(|| metadata["XMP-GCamera:MicroVideoOffset"].as_u64())
        .filter(|length| *length > 0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn values_are_read_as_written_by_the_tool() {
        let exposure = exposure(&json!({
            "IFD0:Make": "SONY", "IFD0:Model": "ILCE-7M4",
            "ExifIFD:ExposureTime": "1/125", "ExifIFD:FNumber": 13.0, "ExifIFD:ISO": 1250,
            "ExifIFD:FocalLength": "21.0 mm", "Composite:LensID": "Unknown (0)",
            "Composite:GPSLatitude": "+48.50000000", "Composite:GPSLongitude": "-0.25000000",
        }));
        assert_eq!(exposure.camera.as_deref(), Some("Sony ILCE-7M4"));
        assert_eq!(exposure.lens, None);
        assert_eq!(exposure.exposure_time_seconds, Some(0.008));
        assert_eq!(exposure.sensitivity, Some(1250));
        assert_eq!(exposure.focal_length_millimetres, Some(21.0));
        assert_eq!(exposure.latitude, Some(48.5));
        assert_eq!(exposure.longitude, Some(-0.25));
    }

    #[test]
    fn stars_are_read_from_one_to_five() {
        for (written, expected) in [
            (json!(1), Some(1)),
            (json!(5), Some(5)),
            (json!("4"), Some(4)),
            (json!(" 2.6 "), Some(3)),
            (json!(0), None),
            (json!(-1), None),
            (json!("-1"), None),
            (json!(6), None),
            (json!("3 stars"), None),
            (json!("1.2.3"), None),
            (json!(true), None),
            (json!([3]), None),
        ] {
            let metadata = json!({ "XMP-xmp:Rating": written });
            assert_eq!(rating(&metadata), expected, "{written}");
        }
        assert_eq!(rating(&json!({ "IFD0:Rating": 4 })), Some(4));
        let both = json!({ "XMP-xmp:Rating": -1, "IFD0:Rating": 4 });
        assert_eq!(rating(&both), None);
        assert_eq!(rating(&json!({})), None);
    }

    #[test]
    fn keywords_are_read_once() {
        let written = json!({
            "IPTC:Keywords": ["Japon", 2026, " "],
            "XMP-dc:Subject": "Japon",
        });
        assert_eq!(keywords(&written), ["Japon", "2026"]);
        assert_eq!(keywords(&json!({})), [] as [String; 0]);
    }

    #[test]
    fn a_position_of_zero_is_no_position() {
        let exposure = exposure(&json!({
            "Composite:GPSLatitude": "+0.00000000", "Composite:GPSLongitude": "+0.00000000",
        }));
        assert_eq!(exposure.latitude, None);
    }

    #[test]
    fn the_length_of_a_motion_clip_is_found() {
        let modern = json!({ "XMP-GContainer:ContainerDirectory": [
            { "Item": { "Semantic": "Primary" } },
            { "Item": { "Semantic": "MotionPhoto", "Length": 12 } },
        ]});
        assert_eq!(appended_video_length(&modern), Some(12));
        let old = json!({ "XMP-GCamera:MicroVideoOffset": 7 });
        assert_eq!(appended_video_length(&old), Some(7));
        assert_eq!(appended_video_length(&json!({})), None);
    }
}
