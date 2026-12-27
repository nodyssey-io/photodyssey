//! Where generated images live. They are addressed by content, written under a temporary
//! name and then renamed. Full size images and videos form two caches with a size limit.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageSize {
    Thumbnail,
    Preview,
    Full,
}

impl ImageSize {
    /// Longest side.
    #[must_use]
    pub fn pixels(self) -> u32 {
        match self {
            Self::Thumbnail => 400,
            Self::Preview => 1920,
            Self::Full => 3840,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ImageStore {
    generated: PathBuf,
    full_cache: PathBuf,
    work: PathBuf,
    full_cache_limit_bytes: u64,
    video_cache: PathBuf,
    video_cache_limit_bytes: u64,
}

/// A temporary directory for one rendering, removed when dropped.
#[derive(Debug)]
pub struct Workspace {
    path: PathBuf,
}

impl Workspace {
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    /// Makes `original` reachable under a name of our own.
    pub fn link(&self, original: &Path, name: &str) -> io::Result<PathBuf> {
        let link = self.file(name);
        std::os::unix::fs::symlink(original, &link)?;
        Ok(link)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        // Removing a link never touches its target.
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn name(content_hash: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(content_hash)
}

/// Removes the least recently used files of a cache beyond the limit, but never `kept`.
fn evict(cache: &Path, limit_bytes: u64, kept: &Path) -> io::Result<()> {
    let mut files = Vec::new();
    let mut total = 0;
    for entry in fs::read_dir(cache)? {
        let entry = entry?;
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        total += metadata.len();
        files.push((metadata.modified()?, metadata.len(), entry.path()));
    }
    files.sort();
    for (_, size, path) in files {
        if total <= limit_bytes {
            break;
        }
        if path != kept {
            // Someone else may have removed it.
            let _ = fs::remove_file(path);
            total -= size;
        }
    }
    Ok(())
}

impl ImageStore {
    #[must_use]
    pub fn new(
        data_directory: &Path,
        full_cache_limit_bytes: u64,
        video_cache_limit_bytes: u64,
    ) -> Self {
        let data_directory =
            std::path::absolute(data_directory).unwrap_or_else(|_| data_directory.to_path_buf());
        Self {
            generated: data_directory.join("generated"),
            full_cache: data_directory.join("cache").join("full"),
            work: data_directory.join("work"),
            full_cache_limit_bytes,
            video_cache: data_directory.join("cache").join("video"),
            video_cache_limit_bytes,
        }
    }

    /// Removes what an interrupted server left behind.
    pub fn remove_leftovers(&self) -> io::Result<()> {
        match fs::remove_dir_all(&self.work) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    pub fn workspace(&self) -> io::Result<Workspace> {
        let path = self.work.join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&path)?;
        Ok(Workspace { path })
    }

    fn directory(&self, content_hash: &[u8]) -> PathBuf {
        let name = name(content_hash);
        self.generated.join(&name[..2.min(name.len())]).join(name)
    }

    /// The path of an image, generated or not.
    #[must_use]
    pub fn path(&self, content_hash: &[u8], size: ImageSize) -> PathBuf {
        match size {
            ImageSize::Full => self.full_cache.join(format!("{}.jpg", name(content_hash))),
            _ => self
                .directory(content_hash)
                .join(format!("{}.jpg", size.pixels())),
        }
    }

    #[must_use]
    pub fn has_import_images(&self, content_hash: &[u8]) -> bool {
        [ImageSize::Thumbnail, ImageSize::Preview]
            .iter()
            .all(|size| self.path(content_hash, *size).is_file())
    }

    /// Moves a finished file into place.
    pub fn publish(&self, file: &Path, content_hash: &[u8], size: ImageSize) -> io::Result<()> {
        let target = self.path(content_hash, size);
        if let Some(directory) = target.parent() {
            fs::create_dir_all(directory)?;
        }
        fs::rename(file, &target)?;
        if size == ImageSize::Full {
            evict(&self.full_cache, self.full_cache_limit_bytes, &target)?;
        }
        Ok(())
    }

    /// The path of a converted video, there or not.
    #[must_use]
    pub fn video_path(&self, content_hash: &[u8]) -> PathBuf {
        self.video_cache.join(format!("{}.mp4", name(content_hash)))
    }

    /// Moves a converted video into the cache.
    pub fn publish_video(&self, file: &Path, content_hash: &[u8]) -> io::Result<()> {
        let target = self.video_path(content_hash);
        fs::create_dir_all(&self.video_cache)?;
        fs::rename(file, &target)?;
        evict(&self.video_cache, self.video_cache_limit_bytes, &target)
    }

    /// Marks a cached file as used, which the eviction looks at.
    pub fn touch(&self, path: &Path) {
        if let Ok(file) = File::options().write(true).open(path) {
            let _ = file.set_modified(SystemTime::now());
        }
    }

    /// Removes the cached full size image, if any.
    pub fn remove_full(&self, content_hash: &[u8]) {
        let _ = fs::remove_file(self.path(content_hash, ImageSize::Full));
    }

    /// Removes every image and the video of a content that left the library.
    pub fn remove(&self, content_hash: &[u8]) {
        self.remove_full(content_hash);
        let _ = fs::remove_file(self.video_path(content_hash));
        let _ = fs::remove_dir_all(self.directory(content_hash));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_least_recently_used_full_images_are_evicted() {
        let data = tempfile::TempDir::new().unwrap();
        let store = ImageStore::new(data.path(), 250, 250);
        let workspace = store.workspace().unwrap();
        let publish = |hash: u8, age: u64| {
            let file = workspace.file("image.jpg");
            fs::write(&file, [0_u8; 100]).unwrap();
            File::options()
                .write(true)
                .open(&file)
                .unwrap()
                .set_modified(SystemTime::now() - Duration::from_secs(age))
                .unwrap();
            store.publish(&file, &[hash], ImageSize::Full).unwrap();
        };
        publish(1, 300);
        publish(2, 200);
        store.touch(&store.path(&[1], ImageSize::Full));
        publish(3, 0);
        let exists = |hash: u8| store.path(&[hash], ImageSize::Full).exists();
        assert!(exists(1) && !exists(2) && exists(3));
    }
}
