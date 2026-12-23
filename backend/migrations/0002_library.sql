CREATE TABLE source_directories (
    identifier      TEXT NOT NULL PRIMARY KEY,
    -- Canonical absolute path, as raw bytes: a path need not be valid UTF-8.
    path            BLOB NOT NULL UNIQUE,
    created_at      INTEGER NOT NULL,
    available       INTEGER NOT NULL DEFAULT 1,
    last_scanned_at INTEGER
) STRICT;

CREATE TABLE media_items (
    identifier               TEXT NOT NULL PRIMARY KEY,
    -- BLAKE3 of the whole file.
    content_hash             BLOB NOT NULL UNIQUE,
    media_kind               TEXT NOT NULL,
    format                   TEXT NOT NULL,
    width                    INTEGER NOT NULL,
    height                   INTEGER NOT NULL,
    duration_seconds         REAL,
    -- Local time without a zone, `2026-07-14T09:30:00`.
    captured_at_local        TEXT,
    capture_day              TEXT,
    capture_offset_minutes   INTEGER,
    capture_precision        TEXT,
    capture_date_origin      TEXT,
    capture_date_uncertain   INTEGER NOT NULL,
    high_dynamic_range       INTEGER NOT NULL,
    motion_offset            INTEGER,
    motion_length            INTEGER,
    camera                   TEXT,
    lens                     TEXT,
    exposure_time_seconds    REAL,
    aperture                 REAL,
    sensitivity              INTEGER,
    focal_length_millimetres REAL,
    latitude                 REAL,
    longitude                REAL,
    placeholder              BLOB,
    -- Version of the rules that produced the generated images.
    rendering_version        INTEGER NOT NULL,
    added_at                 INTEGER NOT NULL
) STRICT;

-- Serves a month in display order. Undated items (NULL) come last in a descending order.
CREATE INDEX media_items_timeline ON media_items (captured_at_local DESC, identifier);
-- Serves the date tree and the month counts from the index alone.
CREATE INDEX media_items_day ON media_items (capture_day);

-- Kept apart: these are large and would slow down reading the timeline.
CREATE TABLE media_metadata (
    media_item TEXT NOT NULL PRIMARY KEY REFERENCES media_items (identifier) ON DELETE CASCADE,
    exiftool   TEXT NOT NULL
) STRICT;

CREATE TABLE media_files (
    identifier       INTEGER PRIMARY KEY,
    source_directory TEXT NOT NULL REFERENCES source_directories (identifier) ON DELETE CASCADE,
    relative_path    BLOB NOT NULL,
    -- The relative path after Unicode normalisation, to compare names.
    path_key         BLOB NOT NULL,
    size             INTEGER NOT NULL,
    modified_ns      INTEGER NOT NULL,
    missing          INTEGER NOT NULL DEFAULT 0,
    -- Absent until the file has been processed.
    media_item       TEXT REFERENCES media_items (identifier),
    UNIQUE (source_directory, path_key)
) STRICT;

CREATE INDEX media_files_item ON media_files (media_item);
CREATE INDEX media_files_source ON media_files (source_directory, media_item);
CREATE INDEX media_files_missing ON media_files (media_item) WHERE missing = 1;

CREATE TABLE indexing_jobs (
    file       INTEGER NOT NULL PRIMARY KEY REFERENCES media_files (identifier) ON DELETE CASCADE,
    -- Modification date of the file: the newest photos go first.
    priority   INTEGER NOT NULL,
    -- Only the images are generated again, after every new photo.
    rendering  INTEGER NOT NULL DEFAULT 0,
    state      TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'running', 'failed')),
    -- Raised each time the file changes, so that an outdated result is not recorded.
    revision   INTEGER NOT NULL DEFAULT 0,
    attempts   INTEGER NOT NULL DEFAULT 0,
    not_before INTEGER NOT NULL DEFAULT 0,
    failure    TEXT
) STRICT;

CREATE INDEX indexing_jobs_queue ON indexing_jobs (state, rendering, priority DESC);

CREATE TABLE indexing_state (
    identifier      INTEGER NOT NULL PRIMARY KEY CHECK (identifier = 1),
    paused          INTEGER NOT NULL,
    -- Files done since the queue was last empty.
    processed_count INTEGER NOT NULL
) STRICT;

INSERT INTO indexing_state (identifier, paused, processed_count) VALUES (1, 0, 0);
