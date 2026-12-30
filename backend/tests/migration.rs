//! A library filled before refs existed is migrated and given its refs.

use std::path::Path;

use photodyssey::configuration::LibrarySettings;
use photodyssey::domain::{DateFilter, Grouping, SortOrder, system_clock};
use photodyssey::services::{Annotations, Library, Sharing};
use photodyssey::storage::Database;
use photodyssey::visibility::GuestLibrary;
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

/// A database as an earlier version left it, with these migrations only.
async fn migrated_with(directory: &Path, names: &[&str]) -> SqlitePool {
    let migrations = tempfile::TempDir::new().unwrap();
    for name in names {
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("migrations")
                .join(name),
            migrations.path().join(name),
        )
        .unwrap();
    }
    let options = SqliteConnectOptions::new()
        .filename(directory.join("photodyssey.sqlite3"))
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .connect_with(options)
        .await
        .unwrap();
    sqlx::migrate::Migrator::new(migrations.path())
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    pool
}

async fn earlier_library(directory: &Path, items: u32) {
    let pool = migrated_with(
        directory,
        &["0001_accounts_and_sessions.sql", "0002_library.sql"],
    )
    .await;
    for index in 0..items {
        let identifier = format!("00000000-0000-4000-8000-{index:012}");
        // No file exists: the originals are never read.
        sqlx::query(
            "INSERT INTO media_items (identifier, content_hash, media_kind, format, width,
                 height, capture_date_uncertain, high_dynamic_range, camera, lens,
                 rendering_version, added_at)
             VALUES (?, ?, 'photo', 'jpeg', 40, 30, 0, 0, 'Sony ILCE-7M4', ?, 1, 0)",
        )
        .bind(&identifier)
        .bind(index.to_le_bytes().to_vec())
        .bind((index % 2 == 0).then_some("FE 35mm"))
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO media_metadata (media_item, exiftool) VALUES (?, ?)")
            .bind(&identifier)
            .bind(r#"{"IPTC:Keywords":["sea","Sea"],"XMP-dc:Subject":"sea"}"#)
            .execute(&pool)
            .await
            .unwrap();
    }
    pool.close().await;
}

#[tokio::test]
async fn an_earlier_library_gets_its_refs_from_what_was_stored() {
    let directory = tempfile::TempDir::new().unwrap();
    // More than one batch.
    earlier_library(directory.path(), 450).await;
    let database = Database::open(directory.path()).await.unwrap();
    let library = Library::new(
        database.clone(),
        LibrarySettings::new(directory.path().to_owned()),
        system_clock(),
    );
    let annotations = Annotations::new(database.clone(), system_clock());
    let timeline = library.timeline(&DateFilter::All).await.unwrap();
    assert_eq!(timeline.months[0].count, 450);
    assert!(annotations.refs_of_type("Camera").await.unwrap().is_empty());

    library.indexer().backfill_refs().await.unwrap();
    // Doing it again changes nothing.
    library.indexer().backfill_refs().await.unwrap();

    for (ref_type, name, count) in [
        ("Camera", "Sony ILCE-7M4", 450),
        ("Lens", "FE 35mm", 225),
        ("Keyword", "sea", 450),
    ] {
        let refs = annotations.refs_of_type(ref_type).await.unwrap();
        assert_eq!(refs.len(), 1, "{ref_type}");
        assert_eq!(refs[0].label.name, name);
        assert_eq!(refs[0].media_count, count, "{ref_type}");
    }
    assert!(database.pending_metadata(1).await.unwrap().is_empty());
    database.close().await;
}

#[tokio::test]
async fn refs_made_before_displays_existed_follow_their_types() {
    let directory = tempfile::TempDir::new().unwrap();
    let pool = migrated_with(
        directory.path(),
        &[
            "0001_accounts_and_sessions.sql",
            "0002_library.sql",
            "0003_refs.sql",
        ],
    )
    .await;
    for statement in [
        "INSERT INTO ref_types
             (key, name_en, name_fr, icon, color, visible_to_guests, built_in, position)
         VALUES ('Boat', NULL, 'Bateau', 'star', 'red', 1, 0, 1000)",
        "INSERT INTO ref_nodes (number, identifier, ref_type, name, name_key, created_at)
         VALUES (1, '00000000-0000-4000-8000-000000000001', 'Album', 'Trip', 'trip', 0)",
        "INSERT INTO ref_closure (ancestor, descendant, depth) VALUES (1, 1, 0)",
    ] {
        sqlx::query(statement).execute(&pool).await.unwrap();
    }
    pool.close().await;

    let database = Database::open(directory.path()).await.unwrap();
    let annotations = Annotations::new(database.clone(), system_clock());
    let types = annotations.ref_types().await.unwrap();
    assert_eq!(types.len(), 14);
    for entry in types {
        let ref_type = entry.ref_type;
        let order = if ref_type.key == "Album" {
            SortOrder::Ascending
        } else {
            SortOrder::Descending
        };
        assert_eq!(ref_type.sort_order, order, "{}", ref_type.key);
        assert_eq!(ref_type.grouping, Grouping::Month, "{}", ref_type.key);
    }
    let albums = annotations.refs_of_type("Album").await.unwrap();
    let detail = annotations
        .ref_detail(albums[0].label.identifier)
        .await
        .unwrap();
    assert_eq!(detail.entry.label.name, "Trip");
    assert_eq!((detail.sort_order, detail.grouping), (None, None));
    database.close().await;
}

/// Links made before the texts of other refs could be shared do not share them.
#[tokio::test]
async fn links_made_before_ref_texts_could_be_shared_keep_them_to_themselves() {
    let directory = tempfile::TempDir::new().unwrap();
    let pool = migrated_with(
        directory.path(),
        &[
            "0001_accounts_and_sessions.sql",
            "0002_library.sql",
            "0003_refs.sql",
            "0004_display.sql",
            "0005_sharing.sql",
        ],
    )
    .await;
    for statement in [
        "INSERT INTO ref_nodes (number, identifier, ref_type, name, name_key, created_at)
         VALUES (1, '00000000-0000-4000-8000-000000000001', 'Album', 'Trip', 'trip', 0)",
        "INSERT INTO ref_closure (ancestor, descendant, depth) VALUES (1, 1, 0)",
        "INSERT INTO share_links (identifier, ref_node, name, secret_hash, include_captions,
             include_capture_date, include_camera_metadata, include_location,
             allow_original_download, created_at)
         VALUES ('00000000-0000-4000-8000-000000000002', 1, 'Family', x'00', 1, 1, 0, 1, 0, 0),
                ('00000000-0000-4000-8000-000000000003', 1, 'Friends', x'01', 0, 0, 1, 0, 1, 1)",
    ] {
        sqlx::query(statement).execute(&pool).await.unwrap();
    }
    pool.close().await;

    let database = Database::open(directory.path()).await.unwrap();
    let guests = GuestLibrary::new(database.clone());
    let links = Sharing::new(database.clone(), system_clock(), guests)
        .links(None)
        .await
        .unwrap();
    let kept: Vec<(&str, bool, bool, bool, bool)> = links
        .iter()
        .map(|link| {
            (
                link.name.as_str(),
                link.options.include_captions,
                link.options.include_location,
                link.options.allow_original_download,
                link.options.include_ref_texts,
            )
        })
        .collect();
    assert_eq!(
        kept,
        [
            ("Friends", false, false, true, false),
            ("Family", true, true, false, false),
        ]
    );
    database.close().await;
}

/// One thing done to the annotations of a photo, and undone: its mark, caption or ref.
const CHANGES: [(&str, &str); 10] = [
    (
        "mark",
        "UPDATE media_items SET never_shared = 1 WHERE identifier = ?",
    ),
    (
        "unmark",
        "UPDATE media_items SET never_shared = 0 WHERE identifier = ?",
    ),
    (
        "caption",
        "UPDATE media_items SET caption = 'words' WHERE identifier = ?",
    ),
    (
        "uncaption",
        "UPDATE media_items SET caption = '' WHERE identifier = ?",
    ),
    (
        "attach",
        "INSERT OR IGNORE INTO media_refs (media_item, ref_node, origin, created_at)
         VALUES (?, 1, 'manual', 0)",
    ),
    (
        "detach",
        "DELETE FROM media_refs WHERE media_item = ? AND origin = 'manual'",
    ),
    (
        "rate",
        "UPDATE media_items SET rating_origin = 'manual' WHERE identifier = ?",
    ),
    (
        "unrate",
        "UPDATE media_items SET rating_origin = NULL WHERE identifier = ?",
    ),
    (
        "date",
        "UPDATE media_items SET capture_date_origin = 'manual' WHERE identifier = ?",
    ),
    (
        "undate",
        "UPDATE media_items SET capture_date_origin = NULL WHERE identifier = ?",
    ),
];

async fn run(pool: &SqlitePool, sql: &'static str, item: &str) {
    sqlx::query(sql).bind(item).execute(pool).await.unwrap();
}

async fn annotated(pool: &SqlitePool) -> Vec<String> {
    sqlx::query_scalar("SELECT media_item FROM annotated_items ORDER BY media_item")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// A photo with a mark, a caption, a ref attached by hand, or stars or a date set by hand
/// is annotated, in whatever order
/// they come and go, in a library that was annotated before marks existed.
#[tokio::test]
async fn marks_count_as_annotations_in_a_library_annotated_before_them() {
    let directory = tempfile::TempDir::new().unwrap();
    let pool = migrated_with(
        directory.path(),
        &[
            "0001_accounts_and_sessions.sql",
            "0002_library.sql",
            "0003_refs.sql",
            "0004_display.sql",
        ],
    )
    .await;
    sqlx::query(
        "INSERT INTO ref_nodes (number, identifier, ref_type, name, name_key, created_at)
         VALUES (1, '00000000-0000-4000-8000-000000000001', 'Album', 'Trip', 'trip', 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let items: Vec<String> = (0..4)
        .map(|index| format!("00000000-0000-4000-8000-{index:012}"))
        .collect();
    for (index, item) in (0_u8..).zip(&items) {
        sqlx::query(
            "INSERT INTO media_items (identifier, content_hash, media_kind, format, width,
                 height, capture_date_uncertain, high_dynamic_range, rendering_version,
                 added_at)
             VALUES (?, ?, 'photo', 'jpeg', 40, 30, 0, 0, 1, 0)",
        )
        .bind(item)
        .bind(vec![index])
        .execute(&pool)
        .await
        .unwrap();
    }
    // Before 0005: a caption, a ref, both, and nothing.
    for (change, item) in [(2, 0), (4, 1), (2, 2), (4, 2)] {
        run(&pool, CHANGES[change].1, &items[item]).await;
    }
    assert_eq!(annotated(&pool).await, items[..3]);
    pool.close().await;

    Database::open(directory.path())
        .await
        .unwrap()
        .close()
        .await;
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(directory.path().join("photodyssey.sqlite3"))
            .foreign_keys(true),
    )
    .await
    .unwrap();
    assert_eq!(annotated(&pool).await, items[..3]);
    // What was annotated before stays so through a mark set and cleared.
    for item in &items {
        run(&pool, CHANGES[0].1, item).await;
    }
    assert_eq!(annotated(&pool).await, items);
    for item in &items {
        run(&pool, CHANGES[1].1, item).await;
    }
    assert_eq!(annotated(&pool).await, items[..3]);
    // The triggers dropped and made again still forget what has nothing left.
    for (change, item) in [(3, 0), (5, 1), (3, 2), (5, 2)] {
        run(&pool, CHANGES[change].1, &items[item]).await;
    }
    assert_eq!(annotated(&pool).await, Vec::<String>::new());

    // Every sequence of four changes, from nothing.
    let item = &items[3];
    for sequence in 0..10_usize.pow(4) {
        for reset in [1, 3, 5, 7, 9] {
            run(&pool, CHANGES[reset].1, item).await;
        }
        let mut held = [false; 5];
        let mut done = Vec::new();
        let mut rest = sequence;
        for _ in 0..4 {
            let change = rest % 10;
            rest /= 10;
            run(&pool, CHANGES[change].1, item).await;
            held[change / 2] = change % 2 == 0;
            done.push(CHANGES[change].0);
            assert_eq!(
                !annotated(&pool).await.is_empty(),
                held.contains(&true),
                "{done:?}"
            );
        }
    }
    pool.close().await;
}

/// Making room for other kinds of operations does not lose what the earlier ones can undo.
#[tokio::test]
async fn earlier_operations_can_still_be_undone() {
    let directory = tempfile::TempDir::new().unwrap();
    let pool = migrated_with(
        directory.path(),
        &[
            "0001_accounts_and_sessions.sql",
            "0002_library.sql",
            "0003_refs.sql",
            "0004_display.sql",
            "0005_sharing.sql",
            "0006_share_ref_texts.sql",
        ],
    )
    .await;
    for statement in [
        "INSERT INTO media_items (identifier, content_hash, media_kind, format, width, height,
             capture_date_uncertain, high_dynamic_range, rendering_version, added_at)
         VALUES ('item', x'00', 'photo', 'jpeg', 40, 30, 0, 0, 1, 0)",
        "INSERT INTO operations (number, identifier, account, created_at, kind)
         VALUES (1, 'operation', 'account', 0, 'caption')",
        "INSERT INTO operation_captions (operation, media_item, previous, applied)
         VALUES (1, 'item', 'before', 'after')",
    ] {
        sqlx::query(statement).execute(&pool).await.unwrap();
    }
    pool.close().await;

    Database::open(directory.path())
        .await
        .unwrap()
        .close()
        .await;
    let options =
        SqliteConnectOptions::new().filename(directory.path().join("photodyssey.sqlite3"));
    let pool = SqlitePoolOptions::new()
        .connect_with(options)
        .await
        .unwrap();
    let kept: (String, String) = sqlx::query_as(
        "SELECT operations.kind, previous FROM operations
         JOIN operation_captions ON operation = operations.number",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kept, ("caption".to_owned(), "before".to_owned()));
}

/// Items indexed before stars were read get them from the stored metadata, by the rules that
/// apply when a file is read.
#[tokio::test]
async fn earlier_items_get_their_stars_from_what_was_stored() {
    let directory = tempfile::TempDir::new().unwrap();
    let pool = migrated_with(
        directory.path(),
        &[
            "0001_accounts_and_sessions.sql",
            "0002_library.sql",
            "0003_refs.sql",
            "0004_display.sql",
            "0005_sharing.sql",
            "0006_share_ref_texts.sql",
            "0007_capture_date_changes.sql",
        ],
    )
    .await;
    let cases: [(&str, Option<i64>); 16] = [
        (r#"{"XMP-xmp:Rating":1}"#, Some(1)),
        (r#"{"XMP-xmp:Rating":5}"#, Some(5)),
        (r#"{"XMP-xmp:Rating":"4"}"#, Some(4)),
        (r#"{"XMP-xmp:Rating":" 2.6 "}"#, Some(3)),
        (r#"{"XMP-xmp:Rating":0}"#, None),
        (r#"{"XMP-xmp:Rating":-1}"#, None),
        (r#"{"XMP-xmp:Rating":"-1"}"#, None),
        (r#"{"XMP-xmp:Rating":6}"#, None),
        (r#"{"XMP-xmp:Rating":"3 stars"}"#, None),
        (r#"{"XMP-xmp:Rating":"1.2.3"}"#, None),
        (r#"{"XMP-xmp:Rating":true}"#, None),
        (r#"{"XMP-xmp:Rating":[3]}"#, None),
        (r#"{"IFD0:Rating":4}"#, Some(4)),
        (r#"{"XMP-xmp:Rating":-1,"IFD0:Rating":4}"#, None),
        (r#"{"XMP-xmp:Rating":null,"IFD0:Rating":2}"#, Some(2)),
        ("{}", None),
    ];
    for (index, (metadata, _)) in (0_u8..).zip(&cases) {
        let identifier = format!("{index:02}");
        sqlx::query(
            "INSERT INTO media_items (identifier, content_hash, media_kind, format, width,
                 height, capture_date_uncertain, high_dynamic_range, rendering_version,
                 added_at)
             VALUES (?, ?, 'photo', 'jpeg', 40, 30, 0, 0, 1, 0)",
        )
        .bind(&identifier)
        .bind(vec![index])
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO media_metadata (media_item, exiftool) VALUES (?, ?)")
            .bind(&identifier)
            .bind(*metadata)
            .execute(&pool)
            .await
            .unwrap();
    }
    pool.close().await;

    Database::open(directory.path())
        .await
        .unwrap()
        .close()
        .await;
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new().filename(directory.path().join("photodyssey.sqlite3")),
    )
    .await
    .unwrap();
    let found: Vec<(i64, Option<String>, Option<i64>)> = sqlx::query_as(
        "SELECT rating, rating_origin, file_rating FROM media_items ORDER BY identifier",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for ((metadata, stars), found) in cases.iter().zip(found) {
        let origin = stars.map(|_| "metadata".to_owned());
        assert_eq!(found, (stars.unwrap_or(0), origin, *stars), "{metadata}");
    }
    assert_eq!(annotated(&pool).await, Vec::<String>::new());
    pool.close().await;
}
