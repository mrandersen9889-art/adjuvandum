-- Add-on packs (author, 2026-12-07: a hybrid of data packs in the app and code contributions on GitHub;
-- the first kind is extra stove rows). A pack is data only, never code: its JSON is checked, then kept
-- here, inside the encrypted database, so it travels with backups. See src-tauri/src/inventory/addons.rs.
CREATE TABLE addon_pack (
    id          TEXT PRIMARY KEY,
    kind        TEXT NOT NULL,
    name        TEXT NOT NULL,
    version     TEXT NOT NULL,
    author      TEXT NOT NULL,
    about       TEXT,
    sha256      TEXT NOT NULL,
    body        TEXT NOT NULL,
    added_at    TEXT NOT NULL,
    modified_at TEXT NOT NULL,
    deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
