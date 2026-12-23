//! A library filled before refs existed is migrated and given its refs.

use std::path::Path;

use photodyssey::configuration::LibrarySettings;
use photodyssey::domain::{DateFilter, Grouping, SortOrder, system_clock};
use photodyssey::services::{Annotations, Library};
use photodyssey::storage::Database;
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
