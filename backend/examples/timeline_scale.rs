//! Times the queries of a synthetic library of 300,000 items, 20,000 refs and 1.5 million
//! attachments:
//!
//! ```sh
//! cargo run --release --example timeline_scale
//! ```

use std::error::Error;
use std::time::Instant;

use photodyssey::authentication::share::ShareSessions;
use photodyssey::configuration::LibrarySettings;
use photodyssey::domain::{
    CaptureDate, DateFilter, Exposure, MediaKind, MonthKey, RefIdentifier, ShareOptions, SortOrder,
    system_clock,
};
use photodyssey::services::{
    Action, Annotations, Filter, ItemSelection, Library, ShareLinkSettings, Sharing,
};
use photodyssey::storage::{Database, FoundFile, NewItem, ScanChanges};
use photodyssey::visibility::{GuestLibrary, GuestScope};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

const ITEMS: u32 = 300_000;
const IN_THE_LARGE_MONTH: u32 = 5_000;

/// A date for each item: one busy month, some undated, the rest spread over twenty years.
fn captured(index: u32) -> Option<String> {
    let time = format!("{:02}:{:02}:{:02}", index % 24, index % 60, index % 59);
    if index < IN_THE_LARGE_MONTH {
        return Some(format!("2026-07-{:02}T{time}", 1 + index % 31));
    }
    if index.is_multiple_of(100) {
        return None;
    }
    let year = 2005 + index % 20;
    let month = 1 + (index / 20) % 12;
    Some(format!(
        "{year}-{month:02}-{:02}T{time}",
        1 + (index / 240) % 28
    ))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let directory = tempfile::TempDir::new()?;
    let database = Database::open(directory.path()).await?;
    let start = Instant::now();
    fill(&database).await?;
    println!("filled {ITEMS} items in {:.0?}", start.elapsed());
    let start = Instant::now();
    annotate(directory.path()).await?;
    println!(
        "filled {REFS} refs and their attachments in {:.0?}",
        start.elapsed()
    );
    let annotations = Annotations::new(database.clone(), system_clock());

    let library = Library::new(
        database.clone(),
        LibrarySettings::new(directory.path().to_path_buf()),
        system_clock(),
    );
    let all = DateFilter::All;
    let month = MonthKey::parse("2026-07").ok_or("month")?;
    for _ in 0..2 {
        let start = Instant::now();
        let tree = library.date_tree().await?;
        println!("/dates: {:.1?} ({} days)", start.elapsed(), tree.days.len());
        let start = Instant::now();
        let timeline = library.timeline(&all).await?;
        println!(
            "/timeline: {:.1?} ({} months)",
            start.elapsed(),
            timeline.months.len()
        );
        for (name, order) in ORDERS {
            let start = Instant::now();
            let items = library.timeline_month(month, &all, order).await?;
            println!(
                "/timeline/2026-07{name}: {:.1?} ({} items)",
                start.elapsed(),
                items.len()
            );
        }
        time_days(&library, &all).await?;
        let start = Instant::now();
        let status = library.indexing_status().await?;
        println!(
            "/indexing-status: {:.1?} ({} processed)",
            start.elapsed(),
            status.processed
        );
        let start = Instant::now();
        let sources = library.source_directories().await?;
        println!(
            "/source-directories: {:.1?} ({} items, {} annotated)",
            start.elapsed(),
            sources[0].item_count,
            sources[0].annotated_item_count
        );
    }
    time_guests(&database, &annotations, directory.path()).await?;
    time_refs(&annotations, directory.path()).await?;
    for _ in 0..3 {
        let start = Instant::now();
        let sources = library.source_directories().await?;
        println!(
            "/source-directories: {:.1?} ({} items, {} annotated)",
            start.elapsed(),
            sources[0].item_count,
            sources[0].annotated_item_count
        );
    }
    Ok(())
}

const ORDERS: [(&str, SortOrder); 2] = [
    ("", SortOrder::Descending),
    ("?order=ascending", SortOrder::Ascending),
];

/// The whole timeline as the route builds it with `days=true`, oldest first, up to the JSON.
async fn time_days(library: &Library, filter: &DateFilter) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let timeline = library
        .timeline(filter)
        .await?
        .in_order(SortOrder::Ascending);
    let days: Vec<_> = timeline
        .months
        .iter()
        .flat_map(|month| &month.days)
        .map(|day| serde_json::json!({ "day": day.day, "count": day.count }))
        .collect();
    let bytes = serde_json::to_string(&days)?.len();
    println!(
        "/timeline?days=true&order=ascending: {:.1?} ({} days, {bytes} bytes)",
        start.elapsed(),
        days.len()
    );
    Ok(())
}

const REFS: u32 = 20_000;

/// The refs of the synthetic library: 50 countries of 20 cities of 10 places, persons,
/// albums of 20 sub-albums, and keywords. Then five attachments for each item.
async fn annotate(directory: &std::path::Path) -> Result<(), Box<dyn Error>> {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(directory.join("photodyssey.sqlite3"))
                .foreign_keys(true),
        )
        .await?;
    // Numbers: countries 1-50, cities 51-1050, places 1051-11050, persons 11051-13050,
    // albums 13051-13250, their sub-albums 13251-17250, keywords 17251-20000.
    let identifier = "lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' ||
        substr(lower(hex(randomblob(2))), 2) || '-8' || substr(lower(hex(randomblob(2))), 2) ||
        '-' || lower(hex(randomblob(6)))";
    for (first, last, ref_type, parent) in [
        (1, 50, "Country", "NULL"),
        (51, 1050, "City", "1 + (n - 51) / 20"),
        (1051, 11050, "Place", "51 + (n - 1051) / 10"),
        (11051, 13050, "Person", "NULL"),
        (13051, 13250, "Album", "NULL"),
        (13251, 17250, "Album", "13051 + (n - 13251) / 20"),
        (17251, 20000, "Keyword", "NULL"),
    ] {
        let sql = format!(
            "WITH RECURSIVE numbers(n) AS (
                 SELECT {first} UNION ALL SELECT n + 1 FROM numbers WHERE n < {last})
             INSERT INTO ref_nodes
                 (number, identifier, ref_type, name, name_key, parent, created_at)
             SELECT n, {identifier}, '{ref_type}', '{ref_type} ' || n,
                    lower('{ref_type} ' || n), {parent}, 0
             FROM numbers"
        );
        sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&pool).await?;
    }
    sqlx::query(
        "WITH RECURSIVE chain(ancestor, descendant, depth) AS (
             SELECT number, number, 0 FROM ref_nodes
             UNION ALL
             SELECT ref_nodes.parent, chain.descendant, chain.depth + 1
             FROM chain JOIN ref_nodes ON ref_nodes.number = chain.ancestor
             WHERE ref_nodes.parent IS NOT NULL)
         INSERT INTO ref_closure SELECT ancestor, descendant, depth FROM chain",
    )
    .execute(&pool)
    .await?;
    // Two items in five are in the first country, so that one ref is very large.
    let place = "CASE WHEN n % 5 < 2 THEN 1051 + n % 200 ELSE 1251 + n % 9800 END";
    for (number, origin) in [
        (place, "manual"),
        ("11051 + n % 2000", "manual"),
        ("13251 + n % 4000", "manual"),
        ("17251 + n % 2750", "metadata"),
        ("11051 + (n / 7 + 1000) % 2000", "caption"),
    ] {
        let sql = format!(
            "WITH items(n, identifier) AS (
                 SELECT CAST(modified_ns AS INTEGER), media_item FROM media_files)
             INSERT OR IGNORE INTO media_refs
                 (media_item, ref_node, origin, created_at)
             SELECT identifier, {number}, '{origin}', 0 FROM items ORDER BY identifier"
        );
        sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&pool).await?;
    }
    let attached: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM media_refs")
        .fetch_one(&pool)
        .await?;
    println!("{attached} attachments");
    pool.close().await;
    Ok(())
}

async fn identifier_of(
    directory: &std::path::Path,
    number: u32,
) -> Result<RefIdentifier, Box<dyn Error>> {
    let pool = SqlitePoolOptions::new()
        .connect_with(SqliteConnectOptions::new().filename(directory.join("photodyssey.sqlite3")))
        .await?;
    let text: String = sqlx::query_scalar("SELECT identifier FROM ref_nodes WHERE number = ?")
        .bind(number)
        .fetch_one(&pool)
        .await?;
    pool.close().await;
    Ok(RefIdentifier::parse(&text).ok_or("identifier")?)
}

macro_rules! timed {
    ($name:expr, $work:expr) => {{
        let start = Instant::now();
        let result = $work.await?;
        println!("{}: {:.1?}", $name, start.elapsed());
        result
    }};
}

#[allow(clippy::too_many_lines)]
async fn time_refs(
    annotations: &Annotations,
    directory: &std::path::Path,
) -> Result<(), Box<dyn Error>> {
    let large = identifier_of(directory, 1).await?;
    let country = identifier_of(directory, 20).await?;
    let person = identifier_of(directory, 11100).await?;
    let album = identifier_of(directory, 13051).await?;
    let month = MonthKey::parse("2026-07").ok_or("month")?;
    let filter = |refs: &[RefIdentifier], date: &str, direct| Filter {
        folder: None,
        missing: false,
        rating: None,
        date: DateFilter::parse((!date.is_empty()).then_some(date)).unwrap_or(DateFilter::All),
        refs: refs.to_vec(),
        direct,
    };
    for round in 0..2 {
        println!("--- round {round}");
        for (name, chosen) in [
            ("very large country (120,000)", filter(&[large], "", false)),
            ("country", filter(&[country], "", false)),
            ("person", filter(&[person], "", false)),
            (
                "large country + person",
                filter(&[large, person], "", false),
            ),
            ("large country, year", filter(&[large], "2020", false)),
            ("large country, month", filter(&[large], "2026-07", false)),
            ("album, direct", filter(&[album], "", true)),
        ] {
            let timeline = timed!(format!("/timeline {name}"), annotations.timeline(&chosen));
            let count: u64 = timeline.months.iter().map(|month| month.count).sum();
            println!("    {count} items");
            for (order_name, order) in ORDERS {
                timed!(
                    format!("/timeline/2026-07{order_name} {name}"),
                    annotations.timeline_month(month, &chosen, order)
                );
            }
        }
        for key in ["Country", "Place", "Album", "Person", "Keyword"] {
            let refs = timed!(format!("section {key}"), annotations.refs_of_type(key));
            println!("    {} refs", refs.len());
        }
        for text in ["", "p", "place 10", "Ville/ci", "country 1", "zzz"] {
            timed!(
                format!("suggestions {text:?}"),
                annotations.suggestions(text, None)
            );
        }
        timed!("ref detail", annotations.ref_detail(large));
        timed!(
            "ref counts in a filter",
            annotations.ref_counts(person, &filter(&[large], "", false))
        );
        timed!("types", annotations.ref_types());
        let everything = ItemSelection::Filter {
            filter: filter(&[], "", false),
            excluded: Vec::new(),
        };
        let summary = timed!(
            "summary of everything",
            annotations.summarize(&everything, None)
        );
        println!(
            "    {} items, {} refs",
            summary.item_count, summary.ref_count
        );
        let part = ItemSelection::Filter {
            filter: filter(&[large], "", false),
            excluded: Vec::new(),
        };
        timed!(
            "summary of the large country",
            annotations.summarize(&part, None)
        );
    }

    // 50,000 items as a list, attached, then taken back.
    let months = annotations.timeline(&filter(&[large], "", false)).await?;
    let mut identifiers = Vec::new();
    for entry in months.months {
        let items = annotations
            .timeline_month(
                entry.month,
                &filter(&[large], "", false),
                SortOrder::Descending,
            )
            .await?;
        identifiers.extend(items.into_iter().map(|item| item.identifier));
        if identifiers.len() >= 50_000 {
            break;
        }
    }
    identifiers.truncate(50_000);
    let selection = ItemSelection::List(identifiers);
    let target = annotations
        .create_ref("Event", "Scale", None)
        .await?
        .entry
        .label
        .identifier;
    let attached = timed!(
        "attach to 50,000",
        annotations.apply(&selection, &Action::Attach(vec![target]), "ada")
    );
    println!("    {} changed", attached.changed);
    timed!(
        "summary of the 50,000",
        annotations.summarize(&selection, None)
    );
    timed!(
        "undo of 50,000",
        annotations.undo(attached.identifier.ok_or("operation")?)
    );
    timed!(
        "caption on 50,000",
        annotations.apply(
            &selection,
            &Action::Caption {
                mode: photodyssey::services::CaptionMode::Replace,
                text: "Trip [[Country/Country 20]]".to_owned(),
            },
            "ada"
        )
    );
    timed!(
        "rename of a ref mentioned in 50,000 captions",
        rename(annotations, country)
    );
    timed!(
        "merge of two large refs",
        annotations.merge_ref(large, country)
    );
    Ok(())
}

/// Every guest route on shares of 5,000 and of 120,000 photos, up to the JSON.
async fn time_guests(
    database: &Database,
    annotations: &Annotations,
    directory: &std::path::Path,
) -> Result<(), Box<dyn Error>> {
    let large = identifier_of(directory, 1).await?;
    let everything = Filter {
        folder: None,
        missing: false,
        rating: None,
        date: DateFilter::All,
        refs: vec![large],
        direct: false,
    };
    // 5,000 photos of the large country, spread over the years, shared through a new ref.
    let mut identifiers = Vec::new();
    for entry in annotations.timeline(&everything).await?.months {
        let items = annotations
            .timeline_month(entry.month, &everything, SortOrder::Descending)
            .await?;
        identifiers.extend(items.into_iter().step_by(24).map(|item| item.identifier));
    }
    identifiers.truncate(5_000);
    let small = annotations
        .create_ref("Event", "Shared", None)
        .await?
        .entry
        .label
        .identifier;
    annotations
        .apply(
            &ItemSelection::List(identifiers),
            &Action::Attach(vec![small]),
            "ada",
        )
        .await?;

    let guests = GuestLibrary::new(database.clone());
    let sharing = Sharing::new(database.clone(), system_clock(), guests);
    let sessions = ShareSessions::new(database.clone(), system_clock());
    let options = ShareOptions {
        include_captions: true,
        include_ref_texts: false,
        include_capture_date: true,
        include_camera_metadata: false,
        include_location: false,
        allow_original_download: false,
    };
    for (name, ref_node) in [("5,000", small), ("120,000", large)] {
        println!("--- guest of a share of {name}");
        let (link, secret) = sharing
            .create(
                ref_node,
                ShareLinkSettings {
                    name: String::new(),
                    options,
                    expires_at: None,
                },
            )
            .await?;
        let token = timed!(
            "open session",
            sessions.open(link.identifier, secret.as_str())
        );
        let resumed = timed!("resume session", sessions.resume(link.identifier, &token));
        let scope = resumed.ok_or("session")?.scope;
        timed!("preview", sharing.preview(ref_node, options));
        time_guest_routes(database, &scope).await?;
    }
    Ok(())
}

async fn time_guest_routes(database: &Database, scope: &GuestScope) -> Result<(), Box<dyn Error>> {
    // Nothing kept yet: what the first request after any change of the library costs.
    let guests = GuestLibrary::new(database.clone());
    let share = timed!("share, cold", guests.share(scope));
    println!("    {} items", share.item_count);
    timed!("share", guests.share(scope));
    let types = timed!("ref types", guests.ref_types(scope));
    let all = Filter {
        folder: None,
        missing: false,
        rating: None,
        date: DateFilter::All,
        refs: Vec::new(),
        direct: false,
    };
    let timeline = timed!("timeline with days", guests.timeline(scope, &all));
    let month = timeline
        .months
        .iter()
        .max_by_key(|month| month.count)
        .ok_or("month")?;
    let items = timed!(
        "largest month",
        guests.timeline_month(scope, month.month, &all, SortOrder::Ascending)
    );
    println!("    {} items", items.len());
    let mut widest = None;
    for one in &types {
        let key = one.ref_type.key.as_str();
        let refs = timed!(format!("section {key}"), guests.refs_of_type(scope, key));
        println!("    {} of {} refs listed", refs.len(), one.ref_count);
        if key == "Person" {
            widest = refs.first().map(|entry| entry.label.identifier);
        }
    }
    let person = widest.ok_or("person")?;
    timed!("ref detail", guests.ref_detail(scope, person));
    timed!("ref children", guests.ref_children(scope, person));
    let filtered = Filter {
        refs: vec![person],
        ..all
    };
    timed!("timeline of a person", guests.timeline(scope, &filtered));
    timed!(
        "largest month of a person",
        guests.timeline_month(scope, month.month, &filtered, SortOrder::Descending)
    );
    let item = items.first().ok_or("item")?.identifier;
    timed!("photo", guests.media_item(scope, item));
    timed!("check before an image", guests.require_shared(scope, item));
    Ok(())
}

async fn rename(
    annotations: &Annotations,
    identifier: RefIdentifier,
) -> Result<(), Box<dyn Error>> {
    let detail = annotations.ref_detail(identifier).await?;
    annotations
        .update_ref(
            identifier,
            photodyssey::services::RefChange {
                revision: detail.revision,
                ref_type: "Country".to_owned(),
                name: "Renamed".to_owned(),
                parent: None,
                aliases: Vec::new(),
                description: String::new(),
                cover: None,
            },
        )
        .await?;
    Ok(())
}

/// Goes through the same operations as indexing, without any file.
async fn fill(database: &Database) -> Result<(), Box<dyn Error>> {
    let source = photodyssey::domain::SourceDirectoryIdentifier::random();
    let now = jiff::Timestamp::now();
    database
        .insert_source_directory(source, b"/photos", now)
        .await?;
    let indices: Vec<u32> = (0..ITEMS).collect();
    for batch in indices.chunks(500) {
        let changed = batch
            .iter()
            .map(|index| {
                let path = format!("{index}.jpg").into_bytes();
                FoundFile {
                    relative_path: path.clone(),
                    path_key: path,
                    size: 1,
                    modified_ns: i64::from(*index),
                }
            })
            .collect();
        let scanned = ScanChanges {
            changed,
            ..ScanChanges::default()
        };
        database.apply_scan_changes(source, &scanned).await?;
    }
    while let Some(job) = database.claim_job(now).await? {
        let index: u32 = std::str::from_utf8(&job.relative_path)?
            .trim_end_matches(".jpg")
            .parse()?;
        let item = NewItem {
            kind: MediaKind::Photo,
            format: "jpeg",
            width: 4000,
            height: 3000,
            duration_seconds: None,
            captured: CaptureDate {
                local: captured(index),
                ..CaptureDate::default()
            },
            high_dynamic_range: false,
            motion: None,
            exposure: Exposure::default(),
            placeholder: Some(vec![7; 25]),
            rendering_version: 1,
            metadata: "{}".to_owned(),
            keywords: Vec::new(),
            rating: None,
        };
        let hash = blake3::hash(&index.to_le_bytes());
        database
            .record_content(&job, hash.as_bytes(), &item, now)
            .await?;
    }
    Ok(())
}
