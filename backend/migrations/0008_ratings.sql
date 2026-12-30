-- Stars from 0 (none) to 5. `rating_origin` says whether they were read from the files or set
-- by hand, which then stays whatever the files say. `file_rating` is what the files say, to
-- go back to it when a rating set by hand is undone.
ALTER TABLE media_items ADD COLUMN rating INTEGER NOT NULL DEFAULT 0
    CHECK (rating BETWEEN 0 AND 5);
ALTER TABLE media_items ADD COLUMN rating_origin TEXT
    CHECK (rating_origin IN ('metadata', 'manual'));
ALTER TABLE media_items ADD COLUMN file_rating INTEGER CHECK (file_rating BETWEEN 1 AND 5);

-- Serves the filter by stars: only the rated items, by day.
CREATE INDEX media_items_rating ON media_items (capture_day, rating) WHERE rating > 0;

-- The items indexed before are given their stars from what was stored of their metadata, by
-- the same rules as when a file is read: XMP before Exif, a number or a text of digits and a
-- point, rounded, from 1 to 5.
WITH written AS (
    SELECT media_item,
           CASE WHEN COALESCE(json_type(exiftool, '$."XMP-xmp:Rating"'), 'null') <> 'null'
                THEN '$."XMP-xmp:Rating"' ELSE '$."IFD0:Rating"' END AS path,
           exiftool
    FROM media_metadata
    WHERE json_valid(exiftool)
),
read AS (
    SELECT media_item, json_type(exiftool, path) AS type,
           trim(json_extract(exiftool, path), char(32, 9, 10, 13)) AS text,
           json_extract(exiftool, path) AS value
    FROM written
),
stars AS (
    SELECT media_item, round(CASE
               WHEN type IN ('integer', 'real') THEN value
               WHEN type = 'text' AND text NOT GLOB '*[^0-9.]*' AND text GLOB '*[0-9]*'
                    AND text NOT GLOB '*.*.*' THEN CAST(text AS REAL)
           END) AS stars
    FROM read
)
UPDATE media_items
SET rating = CAST(stars.stars AS INTEGER), rating_origin = 'metadata',
    file_rating = CAST(stars.stars AS INTEGER)
FROM stars
WHERE media_items.identifier = stars.media_item AND stars.stars BETWEEN 1 AND 5;

-- The ratings an operation replaced.
CREATE TABLE operation_ratings (
    operation       INTEGER NOT NULL REFERENCES operations (number) ON DELETE CASCADE,
    media_item      TEXT NOT NULL REFERENCES media_items (identifier) ON DELETE CASCADE,
    previous        INTEGER NOT NULL,
    previous_origin TEXT,
    applied         INTEGER NOT NULL,
    PRIMARY KEY (operation, media_item)
) STRICT, WITHOUT ROWID;

CREATE INDEX operation_ratings_item ON operation_ratings (media_item);

-- A rating set by hand, no star included, cannot be read again from the files: it counts as
-- an annotation. The triggers that forget what has nothing left are made again to know it.
CREATE TRIGGER annotated_by_rating AFTER UPDATE OF rating_origin ON media_items
WHEN NEW.rating_origin = 'manual'
BEGIN
    INSERT INTO annotated_items (media_item, source)
    SELECT NEW.identifier, (SELECT CASE WHEN MIN(source_directory) = MAX(source_directory)
                     THEN MIN(source_directory) END
         FROM media_files WHERE media_item = NEW.identifier)
    WHERE NOT EXISTS (SELECT 1 FROM annotated_items WHERE media_item = NEW.identifier);
END;

CREATE TRIGGER unannotated_by_rating AFTER UPDATE OF rating_origin ON media_items
WHEN OLD.rating_origin = 'manual' AND NEW.rating_origin IS NOT 'manual'
BEGIN
    DELETE FROM annotated_items
    WHERE media_item = NEW.identifier
      AND NOT EXISTS (SELECT 1 FROM media_items
                      WHERE identifier = NEW.identifier
                        AND (caption <> '' OR never_shared = 1
                             OR capture_date_origin = 'manual'))
      AND NOT EXISTS (SELECT 1 FROM media_refs
                      WHERE media_item = NEW.identifier AND origin = 'manual');
END;

DROP TRIGGER unannotated_by_date;
CREATE TRIGGER unannotated_by_date AFTER UPDATE OF capture_date_origin ON media_items
WHEN OLD.capture_date_origin = 'manual' AND NEW.capture_date_origin IS NOT 'manual'
BEGIN
    DELETE FROM annotated_items
    WHERE media_item = NEW.identifier
      AND NOT EXISTS (SELECT 1 FROM media_items
                      WHERE identifier = NEW.identifier
                        AND (caption <> '' OR never_shared = 1 OR rating_origin = 'manual'))
      AND NOT EXISTS (SELECT 1 FROM media_refs
                      WHERE media_item = NEW.identifier AND origin = 'manual');
END;

DROP TRIGGER unannotated_by_mark;
CREATE TRIGGER unannotated_by_mark AFTER UPDATE OF never_shared ON media_items
WHEN NEW.never_shared = 0
BEGIN
    DELETE FROM annotated_items
    WHERE media_item = NEW.identifier
      AND NOT EXISTS (SELECT 1 FROM media_items
                      WHERE identifier = NEW.identifier
                        AND (caption <> '' OR capture_date_origin = 'manual'
                             OR rating_origin = 'manual'))
      AND NOT EXISTS (SELECT 1 FROM media_refs
                      WHERE media_item = NEW.identifier AND origin = 'manual');
END;

DROP TRIGGER unannotated_by_hand;
CREATE TRIGGER unannotated_by_hand AFTER DELETE ON media_refs
WHEN OLD.origin = 'manual'
BEGIN
    DELETE FROM annotated_items
    WHERE media_item = OLD.media_item
      AND NOT EXISTS (SELECT 1 FROM media_items
                      WHERE identifier = OLD.media_item
                        AND (caption <> '' OR never_shared = 1
                             OR capture_date_origin = 'manual' OR rating_origin = 'manual'))
      AND NOT EXISTS (SELECT 1 FROM media_refs
                      WHERE media_item = OLD.media_item AND origin = 'manual');
END;

DROP TRIGGER unannotated_by_caption;
CREATE TRIGGER unannotated_by_caption AFTER UPDATE OF caption ON media_items
WHEN NEW.caption = ''
BEGIN
    DELETE FROM annotated_items
    WHERE media_item = NEW.identifier
      AND NOT EXISTS (SELECT 1 FROM media_items
                      WHERE identifier = NEW.identifier
                        AND (never_shared = 1 OR capture_date_origin = 'manual'
                             OR rating_origin = 'manual'))
      AND NOT EXISTS (SELECT 1 FROM media_refs
                      WHERE media_item = NEW.identifier AND origin = 'manual');
END;
