//! Scanning and processing real files, from section 7.2 of the architecture onwards.

mod common;

use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;
use std::time::Duration;

use common::media::{TestLibrary, age, image, snapshot, tag};
use photodyssey::imaging::ImageSize;
use photodyssey::services::{IndexingState, LibraryError};

const TAKEN: &str = "-DateTimeOriginal=2026:07:14 09:30:00";

fn photo(path: &Path, shade: u8) {
    image(path, 64, 48, shade);
    tag(path, &[TAKEN]);
}

#[tokio::test]
async fn the_same_content_at_two_paths_is_one_item() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("a.jpg"), 10);
    std::fs::create_dir(test.photos().join("copy")).unwrap();
    std::fs::copy(
        test.photos().join("a.jpg"),
        test.photos().join("copy/a.jpg"),
    )
    .unwrap();
    age(&test.photos().join("copy/a.jpg"), 60);

    let source = test.index().await;
    assert_eq!(source.item_count, 1);
    let items = test.items().await;
    assert_eq!(items.len(), 1);
    assert_eq!(
        test.files(items[0].identifier).await,
        [
            ("a.jpg".to_owned(), false),
            ("copy/a.jpg".to_owned(), false)
        ]
    );
}

#[tokio::test]
async fn a_moved_file_keeps_its_item() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("a.jpg"), 10);
    let source = test.index().await;
    let before = test.items().await;

    std::fs::create_dir(test.photos().join("2026")).unwrap();
    std::fs::rename(
        test.photos().join("a.jpg"),
        test.photos().join("2026/b.jpg"),
    )
    .unwrap();
    test.rescan(source.identifier).await;

    assert_eq!(test.items().await, before);
    assert_eq!(
        test.files(before[0].identifier).await,
        [("2026/b.jpg".to_owned(), false)]
    );
}

#[tokio::test]
async fn a_changed_file_keeps_its_item_with_new_images() {
    let test = TestLibrary::new().await;
    let path = test.photos().join("a.jpg");
    photo(&path, 10);
    let source = test.index().await;
    let before = test.items().await.remove(0);
    let old_image = test.image(before.identifier, ImageSize::Preview).await;

    image(&path, 32, 96, 200);
    tag(&path, &["-DateTimeOriginal=2025:01:02 03:04:05"]);
    age(&path, 30);
    test.rescan(source.identifier).await;

    let after = test.items().await;
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].identifier, before.identifier);
    assert_ne!(after[0].image_version, before.image_version);
    assert_eq!((after[0].width, after[0].height), (32, 96));
    assert_eq!(
        after[0].captured_at_local.as_deref(),
        Some("2025-01-02T03:04:05")
    );
    assert!(!old_image.exists());
}

#[tokio::test]
async fn editing_one_of_two_copies_makes_a_new_item() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("a.jpg"), 10);
    std::fs::copy(test.photos().join("a.jpg"), test.photos().join("b.jpg")).unwrap();
    age(&test.photos().join("b.jpg"), 60);
    let source = test.index().await;
    let original = test.items().await.remove(0).identifier;

    photo(&test.photos().join("b.jpg"), 200);
    age(&test.photos().join("b.jpg"), 30);
    test.rescan(source.identifier).await;

    assert_eq!(test.items().await.len(), 2);
    assert_eq!(test.files(original).await, [("a.jpg".to_owned(), false)]);
}

#[tokio::test]
async fn files_that_swap_names_keep_their_items() {
    let test = TestLibrary::new().await;
    let (first, second) = (test.photos().join("a.jpg"), test.photos().join("b.jpg"));
    photo(&first, 10);
    photo(&second, 200);
    age(&second, 60);
    let source = test.index().await;
    let mut before: Vec<_> = test.items().await.iter().map(|i| i.identifier).collect();

    let aside = test.root().join("aside.jpg");
    std::fs::rename(&first, &aside).unwrap();
    std::fs::rename(&second, &first).unwrap();
    std::fs::rename(&aside, &second).unwrap();
    test.rescan(source.identifier).await;

    let mut after: Vec<_> = test.items().await.iter().map(|i| i.identifier).collect();
    before.sort_by_key(ToString::to_string);
    after.sort_by_key(ToString::to_string);
    assert_eq!(after, before);
}

#[tokio::test]
async fn a_deleted_file_is_missing_and_still_visible() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("a.jpg"), 10);
    photo(&test.photos().join("b.jpg"), 200);
    let source = test.index().await;
    let item = test.items().await.into_iter().next().unwrap().identifier;
    let name = test.files(item).await.remove(0).0;
    let kept = test.root().join("kept.jpg");
    std::fs::rename(test.photos().join(&name), &kept).unwrap();

    test.rescan(source.identifier).await;
    assert_eq!(test.items().await.len(), 2);
    assert_eq!(test.files(item).await, [(name.clone(), true)]);
    assert!(test.image(item, ImageSize::Thumbnail).await.is_file());
    assert!(matches!(
        test.library.original(item).await,
        Err(LibraryError::OriginalMissing)
    ));

    std::fs::rename(&kept, test.photos().join(&name)).unwrap();
    test.rescan(source.identifier).await;
    assert_eq!(test.files(item).await, [(name, false)]);
    assert!(test.library.original(item).await.is_ok());
}

#[tokio::test]
async fn a_missing_or_empty_source_directory_marks_nothing() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("2026/a.jpg"), 10);
    let source = test.index().await;
    let item = test.items().await.remove(0).identifier;
    let present = [("2026/a.jpg".to_owned(), false)];
    let aside = test.root().join("unmounted");

    // Not there at all.
    std::fs::rename(test.photos(), &aside).unwrap();
    let state = test.rescan(source.identifier).await;
    assert!(!state.available);
    assert_eq!(test.files(item).await, present);

    // An empty mount point, with nothing but what the system hides in it.
    std::fs::create_dir(test.photos()).unwrap();
    std::fs::write(test.photos().join(".DS_Store"), "x").unwrap();
    std::fs::write(test.photos().join("readme.txt"), "not a photo").unwrap();
    let state = test.rescan(source.identifier).await;
    assert!(!state.available);
    assert_eq!(state.item_count, 1);
    assert_eq!(test.files(item).await, present);

    std::fs::remove_dir_all(test.photos()).unwrap();
    std::fs::rename(&aside, test.photos()).unwrap();
    let state = test.rescan(source.identifier).await;
    assert!(state.available);
    assert_eq!(test.files(item).await, present);
}

#[tokio::test]
async fn nothing_is_missing_under_a_directory_that_cannot_be_read() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("locked/a.jpg"), 10);
    photo(&test.photos().join("b.jpg"), 200);
    let source = test.index().await;
    let locked = test.photos().join("locked");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    // The administrator of a test machine can read everything.
    let readable = std::fs::read_dir(&locked).is_ok();

    let state = test.rescan(source.identifier).await;
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert!(state.available);
    if !readable {
        for item in test.items().await {
            assert!(!test.files(item.identifier).await[0].1);
        }
    }
}

#[tokio::test]
async fn links_hidden_files_and_other_files_are_ignored() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("a.jpg"), 10);
    photo(&test.root().join("outside/secret.jpg"), 200);
    symlink(test.root().join("outside"), test.photos().join("linked")).unwrap();
    symlink(
        test.root().join("outside/secret.jpg"),
        test.photos().join("linked.jpg"),
    )
    .unwrap();
    photo(&test.photos().join(".hidden.jpg"), 90);
    photo(&test.photos().join(".thumbnails/b.jpg"), 120);
    std::fs::write(test.photos().join("notes.txt"), "text").unwrap();

    let source = test.index().await;
    assert_eq!(source.item_count, 1);
    assert_eq!(test.items().await.len(), 1);
    assert_eq!(test.failures().await, []);
}

#[tokio::test]
async fn files_that_are_not_what_they_claim_fail_without_retries() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("good.jpg"), 10);
    std::fs::write(test.photos().join("text.jpg"), "not a picture").unwrap();
    std::fs::write(test.photos().join("empty.png"), "").unwrap();
    let whole = test.root().join("whole.jpg");
    image(&whole, 600, 400, 30);
    let bytes = std::fs::read(&whole).unwrap();
    std::fs::write(test.photos().join("cut.jpg"), &bytes[..bytes.len() / 2]).unwrap();
    std::fs::write(test.photos().join("cut.mp4"), b"\0\0\0\x18ftypmp42\0\0\0\0").unwrap();
    for name in ["text.jpg", "empty.png", "cut.jpg", "cut.mp4"] {
        age(&test.photos().join(name), 60);
    }

    test.index().await;
    assert_eq!(test.items().await.len(), 1);
    assert_eq!(
        test.failures().await,
        [
            ("cut.jpg".to_owned(), "damaged"),
            ("cut.mp4".to_owned(), "damaged"),
            ("empty.png".to_owned(), "unsupported"),
            ("text.jpg".to_owned(), "unsupported"),
        ]
    );
    let status = test.library.indexing_status().await.unwrap();
    assert_eq!((status.pending, status.processed, status.failed), (0, 1, 4));
    // Nothing is left behind by the failures.
    let generated = walkdir::WalkDir::new(test.data().join("generated"))
        .into_iter()
        .filter(|entry| entry.as_ref().unwrap().file_type().is_file())
        .count();
    assert_eq!(generated, 2);
    assert_eq!(
        std::fs::read_dir(test.data().join("work")).unwrap().count(),
        0
    );
}

#[tokio::test]
async fn technical_failures_are_retried_a_few_times() {
    let tools = tempfile::TempDir::new().unwrap();
    let slow = tools.path().join("vips");
    let log = tools.path().join("runs");
    std::fs::write(
        &slow,
        format!("#!/bin/sh\necho run >> {}\nexec sleep 30\n", log.display()),
    )
    .unwrap();
    std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o755)).unwrap();
    let test = TestLibrary::with(|settings| {
        settings.tools.vips = slow;
        settings.tools.timeout = Duration::from_secs(1);
    })
    .await;
    photo(&test.photos().join("a.jpg"), 10);

    test.index().await;
    assert_eq!(test.failures().await, [("a.jpg".to_owned(), "timeout")]);
    assert_eq!(std::fs::read_to_string(log).unwrap().lines().count(), 3);
}

#[tokio::test]
async fn a_file_still_being_written_is_left_for_later() {
    let test = TestLibrary::with(|settings| settings.settle_delay = Duration::from_secs(600)).await;
    photo(&test.photos().join("old.jpg"), 10);
    photo(&test.photos().join("new.jpg"), 200);
    age(&test.photos().join("new.jpg"), 0);
    let source = test.index().await;
    assert_eq!(source.item_count, 1);

    age(&test.photos().join("new.jpg"), 900);
    let source = test.rescan(source.identifier).await;
    assert_eq!(source.item_count, 2);
}

#[tokio::test]
async fn the_queue_takes_the_newest_first_pauses_and_resumes_after_a_restart() {
    let test = TestLibrary::new().await;
    for (name, seconds, shade) in [
        ("old.jpg", 9000, 10),
        ("new.jpg", 100, 200),
        ("mid.jpg", 900, 90),
    ] {
        photo(&test.photos().join(name), shade);
        age(&test.photos().join(name), seconds);
    }
    test.library.set_indexing_paused(true).await.unwrap();
    test.index().await;
    let status = test.library.indexing_status().await.unwrap();
    assert_eq!(status.state, IndexingState::Paused);
    assert_eq!(status.pending, 3);
    assert_eq!(test.items().await.len(), 0);
    test.library.set_indexing_paused(false).await.unwrap();

    // Taken by a worker of a server that is then killed.
    let job = test
        .database
        .claim_job(jiff::Timestamp::now())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.relative_path, b"new.jpg");

    // Another server on the same data.
    let database = photodyssey::storage::Database::open(&test.data())
        .await
        .unwrap();
    let library = photodyssey::services::Library::new(
        database,
        test.settings.clone(),
        photodyssey::domain::system_clock(),
    );
    library.start().await.unwrap();
    for _ in 0..600 {
        if library.indexing_status().await.unwrap().processed == 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    library.shutdown().await;
    assert_eq!(test.items().await.len(), 3);
}

#[tokio::test]
async fn names_that_tools_could_misread_are_harmless() {
    let test = TestLibrary::new().await;
    let names = [
        "photo[1].jpg",
        "photo[Q=1,strip].jpg",
        "-o.jpg",
        "@args.jpg",
        "it's \"$(touch hacked)\"; .jpg",
        "line\nbreak.jpg",
        "été %s.jpg",
    ];
    for (shade, name) in (0_u8..).zip(names) {
        photo(&test.photos().join(name), shade * 30);
    }
    let videos = [
        ("concat:a.mp4", "64x48"),
        ("pipe:1.mp4", "48x64"),
        ("-v [x].mp4", "32x32"),
    ];
    for (name, size) in videos {
        common::media::video(&test.photos().join(name), size, "0.3", &[]);
    }
    let before = snapshot(&test.root());
    test.index().await;
    assert_eq!(test.failures().await, []);
    assert_eq!(test.items().await.len(), names.len() + 3);
    assert_eq!(snapshot(&test.root()), before);
}

#[tokio::test]
async fn originals_are_never_touched() {
    let test = TestLibrary::new().await;
    let photos = test.photos();
    image(&photos.join("large.jpg"), 3000, 2000, 10);
    tag(&photos.join("large.jpg"), &[TAKEN, "-Orientation#=6"]);
    common::media::gain_map_image(&photos.join("sub/gain.jpg"));
    common::media::video(&photos.join("sub/clip.mp4"), "64x48", "2", &[]);
    photo(&photos.join("sub/a.jpg"), 90);
    let before = snapshot(&test.root());

    let source = test.index().await;
    for item in test.items().await {
        for size in [ImageSize::Thumbnail, ImageSize::Preview, ImageSize::Full] {
            test.image(item.identifier, size).await;
        }
        test.library.original(item.identifier).await.unwrap();
    }
    test.rescan(source.identifier).await;
    test.library
        .remove_source_directory(source.identifier)
        .await
        .unwrap();

    assert_eq!(snapshot(&test.root()), before);
}

#[tokio::test]
async fn removing_a_source_directory_removes_its_items_and_images() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("a.jpg"), 10);
    photo(&test.root().join("other/b.jpg"), 200);
    std::fs::copy(test.photos().join("a.jpg"), test.root().join("other/a.jpg")).unwrap();
    age(&test.root().join("other/a.jpg"), 60);
    let first = test.index().await;
    let other = test
        .library
        .add_source_directory(test.root().join("other").to_str().unwrap())
        .await
        .unwrap();
    test.settle().await;
    let images: Vec<_> = {
        let mut paths = Vec::new();
        for item in test.items().await {
            paths.push(test.image(item.identifier, ImageSize::Preview).await);
        }
        paths
    };
    assert_eq!(images.len(), 2);

    test.library
        .remove_source_directory(other.identifier)
        .await
        .unwrap();
    assert_eq!(test.items().await.len(), 1);
    assert_eq!(images.iter().filter(|path| path.exists()).count(), 1);
    test.library
        .remove_source_directory(first.identifier)
        .await
        .unwrap();
    assert!(images.iter().all(|path| !path.exists()));
}

#[tokio::test]
async fn source_directories_stay_inside_the_roots_and_apart() {
    let test = TestLibrary::new().await;
    let outside = tempfile::TempDir::new().unwrap();
    symlink(outside.path(), test.photos().join("escape")).unwrap();
    std::fs::create_dir_all(test.photos().join("inner")).unwrap();
    let add = |path: std::path::PathBuf| {
        let library = test.library.clone();
        async move { library.add_source_directory(path.to_str().unwrap()).await }
    };

    for path in [
        outside.path().to_path_buf(),
        outside.path().join("absent"),
        test.photos().join("escape"),
        test.photos().join("../../elsewhere"),
        "photos".into(),
    ] {
        let result = add(path.clone()).await;
        assert!(
            matches!(result, Err(LibraryError::PathNotAllowed)),
            "{}",
            path.display()
        );
        let listing = test.library.list_directory_entries(path.to_str()).await;
        assert!(matches!(listing, Err(LibraryError::PathNotAllowed)));
    }
    assert!(matches!(
        add(test.photos().join("absent")).await,
        Err(LibraryError::DirectoryNotFound)
    ));
    add(test.photos()).await.unwrap();
    for path in [test.photos(), test.photos().join("inner"), test.root()] {
        assert!(matches!(add(path).await, Err(LibraryError::Overlaps)));
    }
}

#[tokio::test]
async fn the_data_directory_cannot_be_indexed() {
    let data_parent = tempfile::TempDir::new().unwrap();
    let test = TestLibrary::with(|settings| {
        settings.source_roots.push(data_parent.path().to_path_buf());
    })
    .await;
    let library = photodyssey::services::Library::new(
        test.database.clone(),
        test.settings.clone(),
        photodyssey::domain::system_clock(),
    );
    for path in [test.data(), test.data().parent().unwrap().to_path_buf()] {
        let result = library.add_source_directory(path.to_str().unwrap()).await;
        assert!(matches!(result, Err(LibraryError::PathNotAllowed)));
    }
}

/// Makes every item look rendered by earlier rules.
async fn age_renderings(test: &TestLibrary) {
    use sqlx::Connection as _;
    let options =
        sqlx::sqlite::SqliteConnectOptions::new().filename(test.data().join("photodyssey.sqlite3"));
    let mut connection = sqlx::SqliteConnection::connect_with(&options)
        .await
        .unwrap();
    sqlx::query("UPDATE media_items SET rendering_version = 1")
        .execute(&mut connection)
        .await
        .unwrap();
}

#[tokio::test]
async fn outdated_images_are_rendered_again_after_new_photos() {
    let test = TestLibrary::new().await;
    // Large enough to have a full size image of its own.
    image(&test.photos().join("a.jpg"), 2400, 64, 10);
    tag(&test.photos().join("a.jpg"), &[TAKEN]);
    let source = test.index().await;
    age_renderings(&test).await;
    let outdated = test.items().await.remove(0);
    let preview = test.image(outdated.identifier, ImageSize::Preview).await;
    let full = test.image(outdated.identifier, ImageSize::Full).await;

    photo(&test.photos().join("b.jpg"), 200);
    age(&test.photos().join("b.jpg"), 7200);
    test.library
        .scan_source_directory(source.identifier)
        .await
        .unwrap();
    test.library.indexer().scans_finished().await;

    // The new photo goes first, although its file is older.
    assert!(test.library.indexer().process_next().await.unwrap());
    let items = test.items().await;
    assert_eq!(items.len(), 2);
    let current = |items: &[photodyssey::domain::MediaSummary]| {
        items
            .iter()
            .find(|item| item.identifier == outdated.identifier)
            .unwrap()
            .image_version
            .clone()
    };
    assert_eq!(current(&items), outdated.image_version);
    assert!(preview.is_file() && full.is_file());

    assert!(test.library.indexer().process_next().await.unwrap());
    assert!(!test.library.indexer().process_next().await.unwrap());
    assert_ne!(current(&test.items().await), outdated.image_version);
    assert!(preview.is_file(), "{preview:?}");
    assert!(!full.is_file(), "{full:?}");
}

#[tokio::test]
async fn outdated_images_stay_when_the_original_is_gone() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("a.jpg"), 10);
    photo(&test.photos().join("b.jpg"), 200);
    let source = test.index().await;
    age_renderings(&test).await;
    let before = test.items().await;

    std::fs::remove_file(test.photos().join("a.jpg")).unwrap();
    std::fs::remove_file(test.photos().join("b.jpg")).unwrap();
    photo(&test.photos().join("c.jpg"), 90);
    test.rescan(source.identifier).await;

    for item in before {
        assert!(test.items().await.contains(&item));
        assert!(
            test.image(item.identifier, ImageSize::Preview)
                .await
                .is_file()
        );
    }
}

#[tokio::test]
async fn missing_images_are_generated_again() {
    let test = TestLibrary::new().await;
    photo(&test.photos().join("a.jpg"), 10);
    let source = test.index().await;
    let item = test.items().await.remove(0);
    let preview = test.image(item.identifier, ImageSize::Preview).await;

    // Found when the image is asked for.
    std::fs::remove_file(&preview).unwrap();
    assert!(matches!(
        test.library
            .image(item.identifier, ImageSize::Preview)
            .await,
        Err(LibraryError::ImageNotAvailable)
    ));
    test.settle().await;
    assert!(preview.is_file());

    // And by a scan.
    std::fs::remove_file(&preview).unwrap();
    test.rescan(source.identifier).await;
    assert!(preview.is_file());
    assert_eq!(test.items().await, [item]);
}

#[tokio::test]
async fn asking_for_a_scan_retries_technical_failures() {
    let tools = tempfile::TempDir::new().unwrap();
    let flaky = tools.path().join("vips");
    let broken = tools.path().join("broken");
    std::fs::write(&broken, "").unwrap();
    std::fs::write(
        &flaky,
        format!(
            "#!/bin/sh\n[ -e {} ] && exec sleep 30\nexec vips \"$@\"\n",
            broken.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&flaky, std::fs::Permissions::from_mode(0o755)).unwrap();
    let test = TestLibrary::with(|settings| {
        settings.tools.vips = flaky;
        settings.tools.timeout = Duration::from_secs(2);
    })
    .await;
    photo(&test.photos().join("a.jpg"), 10);
    let source = test.index().await;
    assert_eq!(test.failures().await, [("a.jpg".to_owned(), "timeout")]);

    std::fs::remove_file(broken).unwrap();
    test.rescan(source.identifier).await;
    assert_eq!(test.failures().await, []);
    assert_eq!(test.items().await.len(), 1);
}

#[tokio::test]
async fn files_still_settling_are_pending_until_the_pass_that_takes_them() {
    let test = TestLibrary::with(|settings| settings.settle_delay = Duration::from_secs(2)).await;
    photo(&test.photos().join("a.jpg"), 10);
    age(&test.photos().join("a.jpg"), 0);
    test.index().await;

    assert_eq!(test.items().await.len(), 0);
    let status = test.library.indexing_status().await.unwrap();
    assert_eq!(status.state, IndexingState::Processing);
    assert_eq!(status.pending, 1);

    // The pass comes by itself, long before the next scheduled scan.
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        test.settle().await;
        if !test.items().await.is_empty() {
            break;
        }
    }
    assert_eq!(test.items().await.len(), 1);
    let status = test.library.indexing_status().await.unwrap();
    assert_eq!(status.state, IndexingState::Idle);
    assert_eq!(status.pending, 0);
}
