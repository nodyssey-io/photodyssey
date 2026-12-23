//! Formats are recognised by content; the extension only serves to skip other files cheaply.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
    Webp,
    JpegXl,
    Heic,
    Mp4,
    QuickTime,
}

const EXTENSIONS: [&str; 10] = [
    "jpg", "jpeg", "png", "webp", "jxl", "heic", "heif", "mp4", "mov", "m4v",
];

/// Enough bytes to recognise any of the formats.
pub const SIGNATURE_BYTES: usize = 16;

#[must_use]
pub fn is_candidate(path: &Path) -> bool {
    path.extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| {
            EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

impl Format {
    #[must_use]
    pub fn recognise(start: &[u8]) -> Option<Self> {
        if start.starts_with(&[0xFF, 0xD8, 0xFF]) {
            return Some(Self::Jpeg);
        }
        if start.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Some(Self::Png);
        }
        if start.starts_with(b"RIFF") && start.get(8..12) == Some(b"WEBP") {
            return Some(Self::Webp);
        }
        if start.starts_with(&[0xFF, 0x0A]) || start.starts_with(b"\0\0\0\x0cJXL \r\n\x87\n") {
            return Some(Self::JpegXl);
        }
        match start.get(4..8)? {
            b"ftyp" => match start.get(8..12)? {
                b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1" => {
                    Some(Self::Heic)
                }
                b"qt  " => Some(Self::QuickTime),
                b"isom" | b"iso2" | b"iso4" | b"iso5" | b"iso6" | b"mp41" | b"mp42" | b"avc1"
                | b"M4V " | b"XAVC" | b"MSNV" | b"3gp4" | b"3gp5" => Some(Self::Mp4),
                _ => None,
            },
            // QuickTime files may start without a type.
            b"moov" | b"mdat" | b"wide" => Some(Self::QuickTime),
            _ => None,
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::Jpeg,
            Self::Png,
            Self::Webp,
            Self::JpegXl,
            Self::Heic,
            Self::Mp4,
            Self::QuickTime,
        ]
        .into_iter()
        .find(|format| format.name() == name)
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::JpegXl => "jxl",
            Self::Heic => "heic",
            Self::Mp4 => "mp4",
            Self::QuickTime => "quicktime",
        }
    }

    /// The extension of the link given to the tools.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::QuickTime => "mov",
            _ => self.name(),
        }
    }

    #[must_use]
    pub fn is_video(self) -> bool {
        matches!(self, Self::Mp4 | Self::QuickTime)
    }

    #[must_use]
    pub fn media_type(name: &str) -> &'static str {
        match name {
            "jpeg" => "image/jpeg",
            "png" => "image/png",
            "webp" => "image/webp",
            "jxl" => "image/jxl",
            "heic" => "image/heic",
            "mp4" => "video/mp4",
            "quicktime" => "video/quicktime",
            _ => "application/octet-stream",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_decides() {
        assert_eq!(
            Format::recognise(b"\xff\xd8\xff\xe1...."),
            Some(Format::Jpeg)
        );
        assert_eq!(
            Format::recognise(b"\0\0\0\x18ftypheic\0\0\0\0"),
            Some(Format::Heic)
        );
        assert_eq!(
            Format::recognise(b"\0\0\0\x18ftypmp42\0\0\0\0"),
            Some(Format::Mp4)
        );
        assert_eq!(Format::recognise(b"not a picture at all"), None);
        assert_eq!(Format::recognise(b""), None);
        assert!(is_candidate(Path::new("A.HEIC")) && !is_candidate(Path::new("a.txt")));
    }
}
