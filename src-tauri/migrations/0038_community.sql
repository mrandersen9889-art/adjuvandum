-- Phase 9: the Community layer (spec: "Community layer (decided)"; docs/phase9-intake.md).
--
-- This household's identity: one row. Both keys (Ed25519 for signing, X25519 for
-- sealing) are derived from the 32-byte seed, which never leaves the device except
-- in the household key file, sealed with the recovery key.
CREATE TABLE community_self (
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    household_id  TEXT NOT NULL,
    name          TEXT NOT NULL,
    seed          BLOB NOT NULL,
    -- "Speaks for" a parish, CERT team or co-op (intake A3).
    group_name    TEXT,
    -- The next package number: each package carries one, so an old copy is refused.
    next_seq      INTEGER NOT NULL DEFAULT 1,
    key_saved_at  TEXT,
    created_at    TEXT NOT NULL,
    modified_at   TEXT NOT NULL
);

-- Households this one has paired with, in person.
CREATE TABLE community_peer (
    id                  TEXT PRIMARY KEY,          -- their household ID
    name                TEXT NOT NULL,
    sign_pk             BLOB NOT NULL,
    box_pk              BLOB NOT NULL,
    group_name          TEXT,
    -- Community: paired and sharing; Cooperation: close friends who plan together (intake A1).
    level               TEXT NOT NULL DEFAULT 'community' CHECK (level IN ('community', 'cooperation')),
    paired_on           TEXT NOT NULL,
    trust_confirmed_on  TEXT NOT NULL,
    -- Cooperations: the "still close?" check, twice a year.
    close_checked_on    TEXT,
    revoked_on          TEXT,
    last_sent_at        TEXT,
    last_received_at    TEXT,
    -- The highest package number received from them; anything at or below it is refused.
    last_seq            INTEGER NOT NULL DEFAULT 0,
    note                TEXT,
    created_at          TEXT NOT NULL,
    modified_at         TEXT NOT NULL
);

-- What this household shares with each paired household (nothing until turned on).
CREATE TABLE community_share (
    peer_id   TEXT NOT NULL REFERENCES community_peer(id) ON DELETE CASCADE,
    category  TEXT NOT NULL CHECK (category IN ('coverage', 'offers', 'needs', 'skills', 'employability', 'town', 'contacts', 'ledger')),
    PRIMARY KEY (peer_id, category)
);

-- Outside contacts shared with a household, ticked one by one (intake B7).
CREATE TABLE community_share_contact (
    peer_id    TEXT NOT NULL REFERENCES community_peer(id) ON DELETE CASCADE,
    person_id  TEXT NOT NULL REFERENCES person(id),
    PRIMARY KEY (peer_id, person_id)
);

-- People in Relationships who belong to a paired household: gifts to them reach the aid ledger.
CREATE TABLE community_peer_person (
    peer_id    TEXT NOT NULL REFERENCES community_peer(id) ON DELETE CASCADE,
    person_id  TEXT NOT NULL REFERENCES person(id),
    PRIMARY KEY (peer_id, person_id)
);

-- The latest share received from each household. Stale after 30 days, removed after 90.
CREATE TABLE community_received (
    peer_id      TEXT PRIMARY KEY REFERENCES community_peer(id) ON DELETE CASCADE,
    received_on  TEXT NOT NULL,
    made_at      TEXT NOT NULL,
    data         TEXT NOT NULL
);

-- The aid ledger: help given and received between households. No balances.
CREATE TABLE aid_entry (
    id           TEXT PRIMARY KEY,
    peer_id      TEXT NOT NULL REFERENCES community_peer(id) ON DELETE CASCADE,
    -- From the side of the household that wrote it.
    direction    TEXT NOT NULL CHECK (direction IN ('given', 'received')),
    kind         TEXT NOT NULL CHECK (kind IN ('gift', 'loan', 'help', 'practice')),
    what         TEXT NOT NULL,
    for_whom     TEXT,
    on_date      TEXT NOT NULL,
    return_due   TEXT,
    returned_on  TEXT,
    -- The household ID that wrote it (this one or the peer).
    author       TEXT NOT NULL,
    gift_id      TEXT,
    deleted      INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT NOT NULL,
    modified_at  TEXT NOT NULL
);
CREATE INDEX aid_entry_peer ON aid_entry(peer_id, on_date);

-- A person who is missing (intake A2): not counted among those who decide, until found.
ALTER TABLE person ADD COLUMN missing_since TEXT;
