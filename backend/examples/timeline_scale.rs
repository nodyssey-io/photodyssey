//! Times the timeline queries on a synthetic library of 300,000 items:
//!
//! ```sh
//! cargo run --release --example timeline_scale
//! ```

use std::error::Error;
use std::time::Instant;

use photodyssey::configuration::LibrarySettings;
use photodyssey::domain::{CaptureDate, DateFilter, Exposure, MediaKind, MonthKey, system_clock};
use photodyssey::services::Library;
use photodyssey::storage::{Database, FoundFile, NewItem, ScanChanges};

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

    let library = Library::new(
        database,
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
        let start = Instant::now();
        let items = library.timeline_month(month, &all).await?;
        println!(
            "/timeline/2026-07: {:.1?} ({} items)",
            start.elapsed(),
            items.len()
        );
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
            "/source-directories: {:.1?} ({} items)",
            start.elapsed(),
            sources[0].item_count
        );
    }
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
        };
        let hash = blake3::hash(&index.to_le_bytes());
        database
            .record_content(&job, hash.as_bytes(), &item, now)
            .await?;
    }
    Ok(())
}
