//! Media files made on the spot with the same tools as the server, and a library to index
//! them with.

// Each test binary uses its own part of these helpers.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use photodyssey::configuration::LibrarySettings;
use photodyssey::domain::{
    DateFilter, MediaIdentifier, MediaSummary, MonthKey, SortOrder, SourceDirectoryIdentifier,
    system_clock,
};
use photodyssey::imaging::ImageSize;
use photodyssey::services::{Library, SourceDirectory};
use photodyssey::storage::Database;
use tempfile::TempDir;

/// Runs a tool that the tests need and returns what it prints.
#[track_caller]
pub fn run<I, S>(program: &str, arguments: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let output = Command::new(program)
        .args(arguments)
        .output()
        .unwrap_or_else(|error| panic!("{program} is needed by the tests: {error}"));
    assert!(
        output.status.success(),
        "{program}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Sets the modification date in the past, so that a file is not taken for one being written.
pub fn age(path: &Path, seconds: u64) {
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(seconds))
        .unwrap();
}

/// A plain JPEG (or PNG, by its extension); different shades give different contents.
pub fn image(path: &Path, width: u32, height: u32, shade: u8) {
    let scratch = TempDir::new().unwrap();
    let black = scratch.path().join("black.v");
    let extension = path.extension().unwrap().to_str().unwrap();
    let output = scratch.path().join(format!("image.{extension}"));
    run(
        "vips",
        [
            OsStr::new("black"),
            black.as_os_str(),
            OsStr::new(&width.to_string()),
            OsStr::new(&height.to_string()),
            OsStr::new("--bands"),
            OsStr::new("3"),
        ],
    );
    run(
        "vips",
        [
            OsStr::new("linear"),
            black.as_os_str(),
            output.as_os_str(),
            OsStr::new("1,1,1"),
            OsStr::new(&format!("{shade},80,160")),
            OsStr::new("--uchar"),
        ],
    );
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Made under a plain name, then moved: `vips` reads suffixes in names.
    std::fs::copy(&output, path).unwrap();
    age(path, 3600);
}

/// Writes metadata into a file, as a camera would have.
pub fn tag(path: &Path, tags: &[&str]) {
    let mut arguments: Vec<&OsStr> = vec![OsStr::new("-q"), OsStr::new("-overwrite_original")];
    arguments.extend(tags.iter().map(OsStr::new));
    arguments.push(path.as_os_str());
    run("exiftool", arguments);
    age(path, 3600);
}

/// A JPEG with a gain map: a dark picture with a square brighter than white.
pub fn gain_map_image(path: &Path) {
    sized_gain_map_image(path, 400, 200, 2);
}

/// The same at another size; the map is `scale` times smaller than the picture.
pub fn sized_gain_map_image(path: &Path, width: u32, height: u32, scale: u32) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let scratch = TempDir::new().unwrap();
    let file = |name: &str| scratch.path().join(name).into_os_string();
    let size = |width: &str, height: &str, name: &str| {
        let black = file(name);
        run(
            "vips",
            [
                "black".as_ref(),
                black.as_os_str(),
                width.as_ref(),
                height.as_ref(),
                "--bands".as_ref(),
                "3".as_ref(),
            ] as [&OsStr; 6],
        );
        black
    };
    let level = |from: &OsStr, to: &str, value: &str| {
        let target = file(to);
        run(
            "vips",
            [
                "linear".as_ref(),
                from,
                target.as_os_str(),
                "1,1,1".as_ref(),
                value.as_ref(),
            ] as [&OsStr; 5],
        );
        target
    };
    let base = size(&width.to_string(), &height.to_string(), "a.v");
    let ground = level(&base, "ground.v", "0.3,0.3,0.3");
    let light = level(&size("100", "100", "b.v"), "light.v", "4,4,4");
    let both = file("both.v");
    run(
        "vips",
        [
            "insert".as_ref(),
            ground.as_os_str(),
            light.as_os_str(),
            both.as_os_str(),
            "0".as_ref(),
            "0".as_ref(),
        ] as [&OsStr; 6],
    );
    let linear = file("linear.v");
    run(
        "vips",
        [
            "copy".as_ref(),
            both.as_os_str(),
            linear.as_os_str(),
            "--interpretation".as_ref(),
            "scrgb".as_ref(),
        ] as [&OsStr; 5],
    );
    run(
        "vips",
        [
            "uhdrsave".as_ref(),
            linear.as_os_str(),
            path.as_os_str(),
            "--gainmap-scale-factor".as_ref(),
            scale.to_string().as_ref(),
        ] as [&OsStr; 5],
    );
    age(path, 3600);
}

/// A JPEG XL in the PQ transfer function, made with the tool of `libjxl`.
pub fn perceptual_quantizer_image(path: &Path) {
    let scratch = TempDir::new().unwrap();
    let source = scratch.path().join("source.ppm");
    let mut bytes = b"P6\n64 32\n65535\n".to_vec();
    for position in 0..64 * 32_u32 {
        // Half dark, half very bright.
        let value: u16 = if position % 64 < 32 { 9000 } else { 52000 };
        for _ in 0..3 {
            bytes.extend(value.to_be_bytes());
        }
    }
    std::fs::write(&source, bytes).unwrap();
    run(
        "cjxl",
        [
            source.as_os_str(),
            path.as_os_str(),
            OsStr::new("-x"),
            OsStr::new("color_space=RGB_D65_202_Rel_PeQ"),
        ],
    );
    age(path, 3600);
}

pub fn video(path: &Path, size: &str, seconds: &str, extra: &[&str]) {
    let mut url = std::ffi::OsString::from("file:");
    url.push(path);
    let source = format!("testsrc=size={size}:rate=10:duration={seconds}");
    let mut arguments: Vec<&OsStr> = ["-v", "error", "-y", "-f", "lavfi", "-i"]
        .iter()
        .map(OsStr::new)
        .collect();
    arguments.push(OsStr::new(&source));
    arguments.extend(extra.iter().map(OsStr::new));
    arguments.extend(["-pix_fmt", "yuv420p", "-f", "mp4"].map(OsStr::new));
    arguments.push(&url);
    run("ffmpeg", arguments);
    age(path, 3600);
}

/// Name, size, modification date and content of everything under a directory.
pub fn snapshot(root: &Path) -> BTreeMap<PathBuf, (u64, SystemTime, String)> {
    walkdir::WalkDir::new(root)
        .into_iter()
        .map(|entry| {
            let entry = entry.unwrap();
            let metadata = entry.metadata().unwrap();
            let content = if metadata.is_file() {
                blake3::hash(&std::fs::read(entry.path()).unwrap()).to_string()
            } else {
                String::new()
            };
            (
                entry.path().to_path_buf(),
                (metadata.len(), metadata.modified().unwrap(), content),
            )
        })
        .collect()
}

/// A library over a temporary source root and data directory, without background workers.
pub struct TestLibrary {
    pub library: Library,
    pub database: Database,
    pub settings: LibrarySettings,
    directory: TempDir,
    data: TempDir,
}

impl TestLibrary {
    pub async fn new() -> Self {
        Self::with(|_| {}).await
    }

    pub async fn with(change: impl FnOnce(&mut LibrarySettings)) -> Self {
        let directory = TempDir::new().unwrap();
        let data = TempDir::new().unwrap();
        std::fs::create_dir(directory.path().join("photos")).unwrap();
        let mut settings = LibrarySettings::new(data.path().to_owned());
        settings.source_roots = vec![directory.path().to_owned()];
        settings.settle_delay = Duration::ZERO;
        settings.retry_delay = Duration::ZERO;
        change(&mut settings);
        let database = Database::open(data.path()).await.unwrap();
        let library = Library::new(database.clone(), settings.clone(), system_clock());
        Self {
            library,
            database,
            settings,
            directory,
            data,
        }
    }

    /// The source root, resolved.
    pub fn root(&self) -> PathBuf {
        self.directory.path().canonicalize().unwrap()
    }

    pub fn photos(&self) -> PathBuf {
        self.root().join("photos")
    }

    pub fn data(&self) -> PathBuf {
        self.data.path().canonicalize().unwrap()
    }

    /// Adds the `photos` directory and indexes it.
    pub async fn index(&self) -> SourceDirectory {
        let source = self
            .library
            .add_source_directory(self.photos().to_str().unwrap())
            .await
            .unwrap();
        self.settle().await;
        self.source(source.identifier).await
    }

    /// Waits for the scans and processes the queue.
    pub async fn settle(&self) {
        self.library.indexer().scans_finished().await;
        while self.library.indexer().process_next().await.unwrap() {}
    }

    pub async fn rescan(&self, source: SourceDirectoryIdentifier) -> SourceDirectory {
        self.library.scan_source_directory(source).await.unwrap();
        self.settle().await;
        self.source(source).await
    }

    pub async fn source(&self, identifier: SourceDirectoryIdentifier) -> SourceDirectory {
        self.library
            .source_directories()
            .await
            .unwrap()
            .into_iter()
            .find(|source| source.identifier == identifier)
            .unwrap()
    }

    /// Every item of the timeline, in order.
    pub async fn items(&self) -> Vec<MediaSummary> {
        let mut items = Vec::new();
        for month in self
            .library
            .timeline(&DateFilter::All)
            .await
            .unwrap()
            .months
        {
            items.extend(
                self.library
                    .timeline_month(month.month, &DateFilter::All, SortOrder::Descending)
                    .await
                    .unwrap(),
            );
        }
        items
    }

    pub async fn month(&self, month: &str, filter: &str) -> Vec<MediaSummary> {
        self.library
            .timeline_month(
                MonthKey::parse(month).unwrap(),
                &DateFilter::parse(Some(filter)).unwrap(),
                SortOrder::Descending,
            )
            .await
            .unwrap()
    }

    /// The names of the files of an item, and whether each is missing.
    pub async fn files(&self, item: MediaIdentifier) -> Vec<(String, bool)> {
        let (_, places) = self.library.media_item(item).await.unwrap();
        places
            .into_iter()
            .map(|place| {
                let path = PathBuf::from(&place.path);
                let relative = path.strip_prefix(self.photos()).unwrap_or(&path);
                (relative.to_string_lossy().into_owned(), place.missing)
            })
            .collect()
    }

    pub async fn image(&self, item: MediaIdentifier, size: ImageSize) -> PathBuf {
        self.library.image(item, size).await.unwrap().path
    }

    pub async fn failures(&self) -> Vec<(String, &'static str)> {
        let mut failures: Vec<_> = self
            .library
            .indexing_failures()
            .await
            .unwrap()
            .into_iter()
            .map(|failure| {
                let name = Path::new(&failure.path)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                (name, failure.reason.name())
            })
            .collect();
        failures.sort();
        failures
    }
}

/// Width and height of an image file.
pub fn dimensions(path: &Path) -> (u32, u32) {
    let field = |name: &str| {
        run(
            "vipsheader",
            [OsStr::new("-f"), OsStr::new(name), path.as_os_str()],
        )
        .trim()
        .parse()
        .unwrap()
    };
    (field("width"), field("height"))
}

/// The header of an image file.
pub fn header(path: &Path) -> String {
    run("vipsheader", [OsStr::new("-a"), path.as_os_str()])
}

/// The names of the tags of an image, with their groups.
pub fn tags(path: &Path) -> String {
    run(
        "exiftool",
        [OsStr::new("-G1"), OsStr::new("-s"), path.as_os_str()],
    )
}
