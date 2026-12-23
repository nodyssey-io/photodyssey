-- How the photos of a ref are shown: the order and grouping of its type, which the ref can
-- replace with its own.
ALTER TABLE ref_types ADD COLUMN sort_order TEXT NOT NULL DEFAULT 'descending'
    CHECK (sort_order IN ('ascending', 'descending'));
ALTER TABLE ref_types ADD COLUMN grouping TEXT NOT NULL DEFAULT 'month'
    CHECK (grouping IN ('month', 'day', 'none'));
-- An album is leafed through from its beginning.
UPDATE ref_types SET sort_order = 'ascending' WHERE key = 'Album';

-- Without a value, the one of the type applies.
ALTER TABLE ref_nodes ADD COLUMN sort_order TEXT
    CHECK (sort_order IN ('ascending', 'descending'));
ALTER TABLE ref_nodes ADD COLUMN grouping TEXT
    CHECK (grouping IN ('month', 'day', 'none'));
