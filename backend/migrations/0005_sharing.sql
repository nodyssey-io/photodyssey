-- A photo that no share shows, whatever it carries.
ALTER TABLE media_items ADD COLUMN never_shared INTEGER NOT NULL DEFAULT 0;
CREATE INDEX media_items_never_shared ON media_items (identifier) WHERE never_shared = 1;

-- The mark cannot be made again from the files, so a marked item counts as annotated:
-- removing its source directory would lose it, and the photo could be shared later. An item
-- stays in `annotated_items` while it has a mark, a caption or a ref attached by hand.
CREATE TRIGGER annotated_by_mark AFTER UPDATE OF never_shared ON media_items
WHEN NEW.never_shared = 1
BEGIN
    INSERT INTO annotated_items (media_item, source)
    SELECT NEW.identifier, (SELECT CASE WHEN MIN(source_directory) = MAX(source_directory)
                     THEN MIN(source_directory) END
         FROM media_files WHERE media_item = NEW.identifier)
    WHERE NOT EXISTS (SELECT 1 FROM annotated_items WHERE media_item = NEW.identifier);
END;

CREATE TRIGGER unannotated_by_mark AFTER UPDATE OF never_shared ON media_items
WHEN NEW.never_shared = 0
BEGIN
    DELETE FROM annotated_items
    WHERE media_item = NEW.identifier
      AND NOT EXISTS (SELECT 1 FROM media_items
                      WHERE identifier = NEW.identifier AND caption <> '')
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
                        AND (caption <> '' OR never_shared = 1))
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
                      WHERE identifier = NEW.identifier AND never_shared = 1)
      AND NOT EXISTS (SELECT 1 FROM media_refs
                      WHERE media_item = NEW.identifier AND origin = 'manual');
END;

-- A guest access to a ref. Deleting or merging the ref removes it: it never moves to
-- another ref.
CREATE TABLE share_links (
    number                  INTEGER PRIMARY KEY AUTOINCREMENT,
    identifier              TEXT NOT NULL UNIQUE,
    ref_node                INTEGER NOT NULL REFERENCES ref_nodes (number) ON DELETE CASCADE,
    name                    TEXT NOT NULL,
    -- BLAKE3 of the secret of the address, which is shown once and not kept.
    secret_hash             BLOB NOT NULL,
    include_captions        INTEGER NOT NULL,
    include_capture_date    INTEGER NOT NULL,
    include_camera_metadata INTEGER NOT NULL,
    include_location        INTEGER NOT NULL,
    allow_original_download INTEGER NOT NULL,
    created_at              INTEGER NOT NULL,
    expires_at              INTEGER,
    last_opened_at          INTEGER
) STRICT;

CREATE INDEX share_links_node ON share_links (ref_node);

CREATE TABLE share_sessions (
    token_hash BLOB NOT NULL PRIMARY KEY,
    share_link INTEGER NOT NULL REFERENCES share_links (number) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX share_sessions_link ON share_sessions (share_link);

-- Changes whenever what a photo carries, or whether it may be shared, does, so that what
-- was computed of a share can be kept. The tree has its own generation in `catalog_state`.
CREATE TABLE sharing_state (
    identifier INTEGER NOT NULL PRIMARY KEY CHECK (identifier = 1),
    generation INTEGER NOT NULL
) STRICT;

INSERT INTO sharing_state (identifier, generation) VALUES (1, 0);

CREATE TRIGGER sharing_attached AFTER INSERT ON media_refs
BEGIN UPDATE sharing_state SET generation = generation + 1; END;
CREATE TRIGGER sharing_detached AFTER DELETE ON media_refs
BEGIN UPDATE sharing_state SET generation = generation + 1; END;
CREATE TRIGGER sharing_reattached AFTER UPDATE ON media_refs
BEGIN UPDATE sharing_state SET generation = generation + 1; END;
CREATE TRIGGER sharing_flagged AFTER UPDATE OF never_shared ON media_items
BEGIN UPDATE sharing_state SET generation = generation + 1; END;
CREATE TRIGGER sharing_item_removed AFTER DELETE ON media_items
BEGIN UPDATE sharing_state SET generation = generation + 1; END;
