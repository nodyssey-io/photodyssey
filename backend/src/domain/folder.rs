//! A directory of a source directory, as photos can be browsed by.

use unicode_normalization::UnicodeNormalization as _;

use super::SourceDirectoryIdentifier;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub source: SourceDirectoryIdentifier,
    /// Relative to the source directory, in composed Unicode form; empty for the source
    /// directory itself.
    pub path: String,
}

impl Folder {
    /// `{source}` or `{source}/2026/July`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (source, path) = match text.split_once('/') {
            Some((source, path)) => (source, Some(path)),
            None => (text, None),
        };
        let plain = |path: &str| {
            path.split('/')
                .all(|name| !matches!(name, "" | "." | "..") && !name.contains('\0'))
        };
        if path.is_some_and(|path| !plain(path)) {
            return None;
        }
        Some(Self {
            source: SourceDirectoryIdentifier::parse(source)?,
            path: path.unwrap_or_default().nfc().collect(),
        })
    }
}
