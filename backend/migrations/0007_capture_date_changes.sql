-- `kind` only accepted the operations known so far. The column is replaced rather than the
-- table: dropping the table would delete what its operations can take back.
ALTER TABLE operations ADD COLUMN new_kind TEXT NOT NULL DEFAULT '';
UPDATE operations SET new_kind = kind;
ALTER TABLE operations DROP COLUMN kind;
ALTER TABLE operations RENAME COLUMN new_kind TO kind;

-- The capture dates an operation replaced.
CREATE TABLE operation_dates (
    operation          INTEGER NOT NULL REFERENCES operations (number) ON DELETE CASCADE,
    media_item         TEXT NOT NULL REFERENCES media_items (identifier) ON DELETE CASCADE,
    previous           TEXT,
    previous_offset    INTEGER,
    previous_precision TEXT,
    previous_origin    TEXT,
    previous_uncertain INTEGER NOT NULL,
    applied            TEXT NOT NULL,
    PRIMARY KEY (operation, media_item)
) STRICT, WITHOUT ROWID;

CREATE INDEX operation_dates_item ON operation_dates (media_item);

-- A date set by hand cannot be read again from the files: it counts as an annotation.
CREATE TRIGGER annotated_by_date AFTER UPDATE OF capture_date_origin ON media_items
WHEN NEW.capture_date_origin = 'manual'
BEGIN
    INSERT INTO annotated_items (media_item, source)
    SELECT NEW.identifier, (SELECT CASE WHEN MIN(source_directory) = MAX(source_directory)
                     THEN MIN(source_directory) END
         FROM media_files WHERE media_item = NEW.identifier)
    WHERE NOT EXISTS (SELECT 1 FROM annotated_items WHERE media_item = NEW.identifier);
END;

CREATE TRIGGER unannotated_by_date AFTER UPDATE OF capture_date_origin ON media_items
WHEN OLD.capture_date_origin = 'manual' AND NEW.capture_date_origin IS NOT 'manual'
BEGIN
    DELETE FROM annotated_items
    WHERE media_item = NEW.identifier
      AND NOT EXISTS (SELECT 1 FROM media_items
                      WHERE identifier = NEW.identifier
                        AND (caption <> '' OR never_shared = 1))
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
                        AND (caption <> '' OR capture_date_origin = 'manual'))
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
                             OR capture_date_origin = 'manual'))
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
                        AND (never_shared = 1 OR capture_date_origin = 'manual'))
      AND NOT EXISTS (SELECT 1 FROM media_refs
                      WHERE media_item = NEW.identifier AND origin = 'manual');
END;
