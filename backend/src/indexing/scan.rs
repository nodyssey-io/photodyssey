//! Listing a source directory and comparing it with what is known (sections 7.1 and 7.2).

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use unicode_normalization::UnicodeNormalization as _;
use walkdir::{DirEntry, WalkDir};

use super::format;
use crate::storage::{FoundFile, KnownFile, ScanChanges};

#[derive(Debug)]
pub struct Listed {
    pub relative_path: Vec<u8>,
    pub size: i64,
    pub modified_ns: i64,
}

#[derive(Debug, Default)]
pub struct Listing {
    pub files: Vec<Listed>,
    /// Directories and files that could not be read: nothing under them is marked missing.
    pub unreadable: Vec<Vec<u8>>,
}

#[must_use]
pub fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    std::ffi::OsString::from_vec(bytes.to_vec()).into()
}

/// The form under which names are compared: macOS and Linux may write accents differently.
pub fn path_key(relative_path: &[u8]) -> Vec<u8> {
    match std::str::from_utf8(relative_path) {
        Ok(text) => text.nfc().collect::<String>().into_bytes(),
        Err(_) => relative_path.to_vec(),
    }
}

pub fn modified_nanoseconds(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_nanos()).unwrap_or(i64::MAX),
        Err(before) => i64::try_from(before.duration().as_nanos()).map_or(i64::MIN, |ns| -ns),
    }
}

fn hidden(entry: &DirEntry) -> bool {
    entry.depth() > 0 && entry.file_name().as_bytes().starts_with(b".")
}

/// Lists the candidate files. Symbolic links and hidden files are left out. Fails if the
/// directory itself cannot be listed.
pub fn list(root: &Path) -> std::io::Result<Listing> {
    // `walkdir` would report this too, but less plainly.
    std::fs::read_dir(root)?;
    let relative = |path: &Path| {
        path.strip_prefix(root)
            .map_or_else(|_| Vec::new(), |path| path.as_os_str().as_bytes().to_vec())
    };
    let mut listing = Listing::default();
    let walk = WalkDir::new(root)
        .min_depth(1)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| !hidden(entry));
    for entry in walk {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                listing
                    .unreadable
                    .push(error.path().map_or_default(relative));
                continue;
            }
        };
        if !entry.file_type().is_file() || !format::is_candidate(entry.path()) {
            continue;
        }
        match entry
            .metadata()
            .map_err(std::io::Error::from)
            .and_then(|metadata| Ok((metadata.len(), metadata.modified()?)))
        {
            Ok((size, modified)) => listing.files.push(Listed {
                relative_path: relative(entry.path()),
                size: i64::try_from(size).unwrap_or(i64::MAX),
                modified_ns: modified_nanoseconds(modified),
            }),
            Err(_) => listing.unreadable.push(relative(entry.path())),
        }
    }
    Ok(listing)
}

fn below(path: &[u8], directory: &[u8]) -> bool {
    directory.is_empty()
        || path == directory
        || (path.starts_with(directory) && path.get(directory.len()) == Some(&b'/'))
}

#[derive(Debug, Default)]
pub struct Difference {
    pub changes: ScanChanges,
    /// Files left for the next pass because they are still being written.
    pub unsettled: usize,
}

/// Whether a scan must be suspended: a directory that was not empty and now is, most likely
/// because a disk is not mounted.
pub fn unexpectedly_empty(listing: &Listing, known: &[KnownFile]) -> bool {
    listing.files.is_empty() && !known.is_empty()
}

pub fn compare(
    listing: Listing,
    known: &[KnownFile],
    now: SystemTime,
    settle_delay: Duration,
) -> Difference {
    let mut by_key: HashMap<&[u8], &KnownFile> = known
        .iter()
        .map(|file| (file.path_key.as_slice(), file))
        .collect();
    let settle_delay = i64::try_from(settle_delay.as_nanos()).unwrap_or(i64::MAX);
    let now = modified_nanoseconds(now);
    let mut difference = Difference::default();
    let mut keys = HashSet::new();
    let mut files = listing.files;
    // Newest first, so that they are queued first.
    files.sort_by(|a, b| (b.modified_ns, &a.relative_path).cmp(&(a.modified_ns, &b.relative_path)));
    for file in files {
        let mut key = path_key(&file.relative_path);
        // Two names that differ only by their normalisation can coexist on some systems.
        if !keys.insert(key.clone()) {
            key.clone_from(&file.relative_path);
            keys.insert(key.clone());
        }
        let known = by_key.remove(key.as_slice());
        if let Some(known) = known
            && known.size == file.size
            && known.modified_ns == file.modified_ns
        {
            if known.missing || known.relative_path != file.relative_path {
                difference
                    .changes
                    .returned
                    .push((known.identifier, file.relative_path));
            }
            continue;
        }
        if now.saturating_sub(file.modified_ns).saturating_abs() < settle_delay {
            difference.unsettled += 1;
            continue;
        }
        difference.changes.changed.push(FoundFile {
            relative_path: file.relative_path,
            path_key: key,
            size: file.size,
            modified_ns: file.modified_ns,
        });
    }
    difference.changes.missing = by_key
        .into_values()
        .filter(|file| {
            !file.missing
                && !listing
                    .unreadable
                    .iter()
                    .any(|directory| below(&file.relative_path, directory))
        })
        .map(|file| file.identifier)
        .collect();
    difference
}

/// The name of a file, for people. Invalid characters are replaced.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_default(OsStr::to_string_lossy)
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(path: &str, modified_ns: i64) -> Listed {
        Listed {
            relative_path: path.as_bytes().to_vec(),
            size: 1,
            modified_ns,
        }
    }

    fn known(identifier: i64, path: &str) -> KnownFile {
        KnownFile {
            identifier,
            path_key: path_key(path.as_bytes()),
            relative_path: path.as_bytes().to_vec(),
            size: 1,
            modified_ns: 5,
            missing: false,
        }
    }

    #[test]
    fn names_are_compared_after_normalisation() {
        let composed = "caf\u{e9}.jpg";
        let decomposed = "cafe\u{301}.jpg";
        assert_eq!(
            path_key(composed.as_bytes()),
            path_key(decomposed.as_bytes())
        );
        let difference = compare(
            Listing {
                files: vec![listed(decomposed, 5)],
                unreadable: Vec::new(),
            },
            &[known(1, composed)],
            SystemTime::now(),
            Duration::ZERO,
        );
        assert!(difference.changes.changed.is_empty() && difference.changes.missing.is_empty());
        assert_eq!(difference.changes.returned.len(), 1);
    }

    #[test]
    fn names_that_are_not_text_are_kept_as_they_are() {
        assert_eq!(path_key(b"\xff.jpg"), b"\xff.jpg");
    }

    #[test]
    fn nothing_is_missing_under_what_could_not_be_read() {
        let difference = compare(
            Listing {
                files: vec![listed("a.jpg", 5)],
                unreadable: vec![b"locked".to_vec()],
            },
            &[
                known(1, "a.jpg"),
                known(2, "locked/b.jpg"),
                known(3, "locked.jpg"),
            ],
            SystemTime::now(),
            Duration::ZERO,
        );
        assert_eq!(difference.changes.missing, [3]);
    }
}
