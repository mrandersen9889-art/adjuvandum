-- Phase 9 stage 3, step 1: Prepare for a visit (docs/phase9-intake.md, "The Table").
--
-- One prepared visit per paired household: the list to take to the Table and when the heads
-- of the household last agreed it. What is shared stays in community_share.

CREATE TABLE community_visit (
    peer_id      TEXT PRIMARY KEY REFERENCES community_peer(id) ON DELETE CASCADE,
    notes        TEXT,
    agreed_by    TEXT,
    agreed_at    TEXT,
    -- Something changed after the heads last agreed.
    changed      INTEGER NOT NULL DEFAULT 0,
    modified_at  TEXT NOT NULL
);

-- bring: something to give, lend or do for them; ask: something we need from them;
-- talk: a question or matter to talk over; promise: something we mean to agree to do.
CREATE TABLE community_visit_item (
    id           TEXT PRIMARY KEY,
    peer_id      TEXT NOT NULL REFERENCES community_peer(id) ON DELETE CASCADE,
    kind         TEXT NOT NULL CHECK (kind IN ('bring', 'ask', 'talk', 'promise')),
    what         TEXT NOT NULL,
    lifeline     TEXT,
    position     INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT NOT NULL,
    modified_at  TEXT NOT NULL
);
CREATE INDEX community_visit_item_peer ON community_visit_item (peer_id, position);
