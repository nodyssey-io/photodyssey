CREATE TABLE ref_types (
    key               TEXT NOT NULL PRIMARY KEY,
    name_en           TEXT,
    name_fr           TEXT,
    icon              TEXT NOT NULL,
    color             TEXT NOT NULL,
    visible_to_guests INTEGER NOT NULL,
    built_in          INTEGER NOT NULL,
    -- Order of the built-in types; user types come after them.
    position          INTEGER NOT NULL
) STRICT;

INSERT INTO ref_types (key, name_en, name_fr, icon, color, visible_to_guests, built_in, position)
VALUES
    ('Album', 'Album', 'Album', 'album', 'blue', 0, 1, 1),
    ('Person', 'Person', 'Personne', 'person', 'purple', 1, 1, 2),
    ('Country', 'Country', 'Pays', 'country', 'green', 1, 1, 3),
    ('Region', 'Region', 'Région', 'region', 'teal', 1, 1, 4),
    ('City', 'City', 'Ville', 'city', 'teal', 1, 1, 5),
    ('Place', 'Place', 'Lieu', 'place', 'green', 1, 1, 6),
    ('Event', 'Event', 'Événement', 'event', 'red', 1, 1, 7),
    ('Activity', 'Activity', 'Activité', 'activity', 'orange', 1, 1, 8),
    ('Animal', 'Animal', 'Animal', 'animal', 'yellow', 1, 1, 9),
    ('Photographer', 'Photographer', 'Photographe', 'photographer', 'pink', 1, 1, 10),
    ('Keyword', 'Keyword', 'Mot-clé', 'keyword', 'gray', 1, 1, 11),
    ('Camera', 'Camera', 'Appareil', 'camera', 'gray', 1, 1, 12),
    ('Lens', 'Lens', 'Objectif', 'lens', 'gray', 1, 1, 13);

CREATE TABLE ref_nodes (
    -- Never reused, so that nothing kept can come to mean another ref.
    number      INTEGER PRIMARY KEY AUTOINCREMENT,
    identifier  TEXT NOT NULL UNIQUE,
    ref_type    TEXT NOT NULL REFERENCES ref_types (key),
    name        TEXT NOT NULL,
    -- The name ignoring case, compared by the application.
    name_key    TEXT NOT NULL,
    parent      INTEGER REFERENCES ref_nodes (number),
    description TEXT NOT NULL DEFAULT '',
    cover       TEXT REFERENCES media_items (identifier) ON DELETE SET NULL,
    revision    INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL,
    -- Last time someone attached or mentioned it.
    used_at     INTEGER,
    -- Distinct items carrying the ref or a descendant; kept by the triggers below and
    -- counted again when the tree changes.
    media_count INTEGER NOT NULL DEFAULT 0
) STRICT;

-- One name for each type under a parent, root refs included.
CREATE UNIQUE INDEX ref_nodes_name ON ref_nodes (ref_type, name_key, IFNULL(parent, 0));
CREATE INDEX ref_nodes_parent ON ref_nodes (parent);
CREATE INDEX ref_nodes_cover ON ref_nodes (cover) WHERE cover IS NOT NULL;

CREATE TABLE ref_aliases (
    ref_node INTEGER NOT NULL REFERENCES ref_nodes (number) ON DELETE CASCADE,
    alias    TEXT NOT NULL,
    PRIMARY KEY (ref_node, alias)
) STRICT;

-- Every ref with itself and each of its ancestors.
CREATE TABLE ref_closure (
    ancestor   INTEGER NOT NULL REFERENCES ref_nodes (number) ON DELETE CASCADE,
    descendant INTEGER NOT NULL REFERENCES ref_nodes (number) ON DELETE CASCADE,
    depth      INTEGER NOT NULL,
    PRIMARY KEY (ancestor, descendant)
) STRICT, WITHOUT ROWID;

CREATE INDEX ref_closure_descendant ON ref_closure (descendant, ancestor);

CREATE TABLE media_refs (
    media_item TEXT NOT NULL REFERENCES media_items (identifier) ON DELETE CASCADE,
    ref_node   INTEGER NOT NULL REFERENCES ref_nodes (number),
    origin     TEXT NOT NULL CHECK (origin IN ('manual', 'caption', 'metadata')),
    author     TEXT,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (media_item, ref_node, origin)
) STRICT, WITHOUT ROWID;

CREATE INDEX media_refs_node ON media_refs (ref_node, media_item, origin);

CREATE TRIGGER media_refs_added AFTER INSERT ON media_refs
BEGIN
    UPDATE ref_nodes SET media_count = media_count + 1
    WHERE number IN (
        SELECT above.ancestor FROM ref_closure AS above
        WHERE above.descendant = NEW.ref_node AND NOT EXISTS (
            SELECT 1 FROM media_refs AS other
            CROSS JOIN ref_closure AS path
              ON path.ancestor = above.ancestor AND path.descendant = other.ref_node
            WHERE other.media_item = NEW.media_item
              AND (other.ref_node <> NEW.ref_node OR other.origin <> NEW.origin)));
END;

CREATE TRIGGER media_refs_removed AFTER DELETE ON media_refs
BEGIN
    UPDATE ref_nodes SET media_count = media_count - 1
    WHERE number IN (
        SELECT above.ancestor FROM ref_closure AS above
        WHERE above.descendant = OLD.ref_node AND NOT EXISTS (
            SELECT 1 FROM media_refs AS other
            CROSS JOIN ref_closure AS path
              ON path.ancestor = above.ancestor AND path.descendant = other.ref_node
            WHERE other.media_item = OLD.media_item));
END;

-- Which refs the text of a ref mentions.
CREATE TABLE description_mentions (
    source INTEGER NOT NULL REFERENCES ref_nodes (number) ON DELETE CASCADE,
    target INTEGER NOT NULL REFERENCES ref_nodes (number) ON DELETE CASCADE,
    PRIMARY KEY (source, target)
) STRICT, WITHOUT ROWID;

CREATE INDEX description_mentions_target ON description_mentions (target);

-- Changes whenever a type, a name, an alias or a place in the tree does, so that what was
-- read of them can be kept.
CREATE TABLE catalog_state (
    identifier INTEGER NOT NULL PRIMARY KEY CHECK (identifier = 1),
    generation INTEGER NOT NULL
) STRICT;

INSERT INTO catalog_state (identifier, generation) VALUES (1, 0);

CREATE TRIGGER ref_types_inserted AFTER INSERT ON ref_types
BEGIN UPDATE catalog_state SET generation = generation + 1; END;
CREATE TRIGGER ref_types_updated AFTER UPDATE ON ref_types
BEGIN UPDATE catalog_state SET generation = generation + 1; END;
CREATE TRIGGER ref_types_deleted AFTER DELETE ON ref_types
BEGIN UPDATE catalog_state SET generation = generation + 1; END;
CREATE TRIGGER ref_nodes_inserted AFTER INSERT ON ref_nodes
BEGIN UPDATE catalog_state SET generation = generation + 1; END;
CREATE TRIGGER ref_nodes_updated AFTER UPDATE OF ref_type, name, parent ON ref_nodes
BEGIN UPDATE catalog_state SET generation = generation + 1; END;
CREATE TRIGGER ref_nodes_deleted AFTER DELETE ON ref_nodes
BEGIN UPDATE catalog_state SET generation = generation + 1; END;
CREATE TRIGGER ref_aliases_inserted AFTER INSERT ON ref_aliases
BEGIN UPDATE catalog_state SET generation = generation + 1; END;
CREATE TRIGGER ref_aliases_deleted AFTER DELETE ON ref_aliases
BEGIN UPDATE catalog_state SET generation = generation + 1; END;

-- What a value read from files means. A deleted ref leaves its row without one, so that
-- later imports do not create it again.
CREATE TABLE metadata_refs (
    kind     TEXT NOT NULL CHECK (kind IN ('camera', 'lens', 'keyword')),
    value    TEXT NOT NULL,
    ref_node INTEGER REFERENCES ref_nodes (number) ON DELETE SET NULL,
    PRIMARY KEY (kind, value)
) STRICT, WITHOUT ROWID;

CREATE INDEX metadata_refs_node ON metadata_refs (ref_node);

ALTER TABLE media_items ADD COLUMN caption TEXT NOT NULL DEFAULT '';
ALTER TABLE media_items ADD COLUMN caption_revision INTEGER NOT NULL DEFAULT 0;
-- Set for the items indexed before refs existed: theirs are made at start.
ALTER TABLE media_items ADD COLUMN metadata_refs_pending INTEGER NOT NULL DEFAULT 1;

CREATE INDEX media_items_pending_refs ON media_items (identifier)
    WHERE metadata_refs_pending = 1;
-- Serves the month counts of a filter from the index alone.
CREATE INDEX media_items_identifier_day ON media_items (identifier, capture_day);

CREATE TABLE operations (
    number     INTEGER PRIMARY KEY,
    identifier TEXT NOT NULL UNIQUE,
    account    TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('attach', 'detach', 'caption')),
    undone     INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX operations_created ON operations (created_at);

-- The attachments an operation added or removed.
CREATE TABLE operation_attachments (
    operation  INTEGER NOT NULL REFERENCES operations (number) ON DELETE CASCADE,
    media_item TEXT NOT NULL REFERENCES media_items (identifier) ON DELETE CASCADE,
    ref_node   INTEGER NOT NULL REFERENCES ref_nodes (number) ON DELETE CASCADE,
    origin     TEXT NOT NULL,
    added      INTEGER NOT NULL,
    author     TEXT,
    created_at INTEGER NOT NULL,
    -- A merge made it impossible to tell apart from another attachment: never undone.
    obsolete   INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX operation_attachments_operation ON operation_attachments (operation, media_item);
CREATE INDEX operation_attachments_item ON operation_attachments (media_item);
CREATE INDEX operation_attachments_node ON operation_attachments (ref_node);

-- The captions an operation changed, before and after.
CREATE TABLE operation_captions (
    number     INTEGER PRIMARY KEY,
    operation  INTEGER NOT NULL REFERENCES operations (number) ON DELETE CASCADE,
    media_item TEXT NOT NULL REFERENCES media_items (identifier) ON DELETE CASCADE,
    previous   TEXT NOT NULL,
    applied    TEXT NOT NULL
) STRICT;

CREATE INDEX operation_captions_operation ON operation_captions (operation);
CREATE INDEX operation_captions_item ON operation_captions (media_item);

-- Which refs those captions mention, to restore them and to rewrite them.
CREATE TABLE operation_caption_refs (
    caption  INTEGER NOT NULL REFERENCES operation_captions (number) ON DELETE CASCADE,
    applied  INTEGER NOT NULL,
    ref_node INTEGER NOT NULL REFERENCES ref_nodes (number) ON DELETE CASCADE,
    PRIMARY KEY (caption, applied, ref_node)
) STRICT, WITHOUT ROWID;

CREATE INDEX operation_caption_refs_node ON operation_caption_refs (ref_node);

-- The items with a caption or a ref attached by hand, which cannot be made again from the
-- files. `source` is set when all their files are in one source directory: removing it
-- would lose them. Kept by the triggers below, to be counted from the index alone.
CREATE TABLE annotated_items (
    media_item TEXT NOT NULL PRIMARY KEY REFERENCES media_items (identifier) ON DELETE CASCADE,
    source     TEXT
) STRICT, WITHOUT ROWID;

CREATE INDEX annotated_items_source ON annotated_items (source) WHERE source IS NOT NULL;

CREATE TRIGGER annotated_by_hand AFTER INSERT ON media_refs
WHEN NEW.origin = 'manual'
BEGIN
    INSERT INTO annotated_items (media_item, source)
    SELECT NEW.media_item, (SELECT CASE WHEN MIN(source_directory) = MAX(source_directory)
                     THEN MIN(source_directory) END
         FROM media_files WHERE media_item = NEW.media_item)
    WHERE NOT EXISTS (SELECT 1 FROM annotated_items WHERE media_item = NEW.media_item);
END;

CREATE TRIGGER unannotated_by_hand AFTER DELETE ON media_refs
WHEN OLD.origin = 'manual'
BEGIN
    DELETE FROM annotated_items
    WHERE media_item = OLD.media_item
      AND NOT EXISTS (SELECT 1 FROM media_items
                      WHERE identifier = OLD.media_item AND caption <> '')
      AND NOT EXISTS (SELECT 1 FROM media_refs
                      WHERE media_item = OLD.media_item AND origin = 'manual');
END;

CREATE TRIGGER annotated_by_caption AFTER UPDATE OF caption ON media_items
WHEN NEW.caption <> ''
BEGIN
    INSERT INTO annotated_items (media_item, source)
    SELECT NEW.identifier, (SELECT CASE WHEN MIN(source_directory) = MAX(source_directory)
                     THEN MIN(source_directory) END
         FROM media_files WHERE media_item = NEW.identifier)
    WHERE NOT EXISTS (SELECT 1 FROM annotated_items WHERE media_item = NEW.identifier);
END;

CREATE TRIGGER unannotated_by_caption AFTER UPDATE OF caption ON media_items
WHEN NEW.caption = ''
BEGIN
    DELETE FROM annotated_items
    WHERE media_item = NEW.identifier
      AND NOT EXISTS (SELECT 1 FROM media_items
                      WHERE identifier = NEW.identifier AND caption <> '')
      AND NOT EXISTS (SELECT 1 FROM media_refs
                      WHERE media_item = NEW.identifier AND origin = 'manual');
END;

CREATE TRIGGER annotated_file_added AFTER INSERT ON media_files
BEGIN
    UPDATE annotated_items SET source = (SELECT CASE WHEN MIN(source_directory) = MAX(source_directory)
                     THEN MIN(source_directory) END
         FROM media_files WHERE media_item = NEW.media_item)
    WHERE media_item = NEW.media_item;
END;

CREATE TRIGGER annotated_file_left AFTER UPDATE OF media_item ON media_files
BEGIN
    UPDATE annotated_items SET source = (SELECT CASE WHEN MIN(source_directory) = MAX(source_directory)
                     THEN MIN(source_directory) END
         FROM media_files WHERE media_item = OLD.media_item)
    WHERE media_item = OLD.media_item;
END;

CREATE TRIGGER annotated_file_joined AFTER UPDATE OF media_item ON media_files
BEGIN
    UPDATE annotated_items SET source = (SELECT CASE WHEN MIN(source_directory) = MAX(source_directory)
                     THEN MIN(source_directory) END
         FROM media_files WHERE media_item = NEW.media_item)
    WHERE media_item = NEW.media_item;
END;

CREATE TRIGGER annotated_file_removed AFTER DELETE ON media_files
BEGIN
    UPDATE annotated_items SET source = (SELECT CASE WHEN MIN(source_directory) = MAX(source_directory)
                     THEN MIN(source_directory) END
         FROM media_files WHERE media_item = OLD.media_item)
    WHERE media_item = OLD.media_item;
END;
