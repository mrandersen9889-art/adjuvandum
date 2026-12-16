-- Water, recorded clearly (author, 2026-11-30). See src-tauri/src/inventory/water.rs.
--
-- A group of water containers is a lot; how full each container is now belongs to that group
-- (partly used, refilled), not to the product. NULL = the product's own "currently filled" figure.
ALTER TABLE lot ADD COLUMN filled_each REAL CHECK (filled_each >= 0);

-- Where more water can be had: listed beside the stored water, never counted as stored.
CREATE TABLE water_source (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    kind         TEXT NOT NULL CHECK (kind IN ('rain', 'well', 'spring', 'surface', 'municipal', 'other')),
    -- In words, as the household says it ("behind the shed"): not a storage location.
    place        TEXT,
    -- What a barrel or cistern holds, when it holds water.
    capacity_gal REAL CHECK (capacity_gal >= 0),
    -- Must be treated before drinking (every untested source).
    treat        INTEGER NOT NULL DEFAULT 1 CHECK (treat IN (0, 1)),
    notes        TEXT,
    created_at   TEXT NOT NULL,
    modified_at  TEXT NOT NULL,
    deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
