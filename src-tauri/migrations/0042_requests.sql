-- Phase 9 stage 2: requests and the group relay (intake E15, A3).
--
-- A request (a need or an offer) is signed by the household that posts it, so it can be
-- passed along by a group's household without anyone being able to change it.

-- This household's own requests: the signed notice as JSON.
CREATE TABLE community_request (
    id           TEXT PRIMARY KEY,
    data         TEXT NOT NULL,
    posted_on    TEXT NOT NULL,
    closed_on    TEXT,
    modified_at  TEXT NOT NULL
);

-- The households each request goes to (chosen when posting).
CREATE TABLE community_request_to (
    request_id  TEXT NOT NULL REFERENCES community_request(id) ON DELETE CASCADE,
    peer_id     TEXT NOT NULL REFERENCES community_peer(id) ON DELETE CASCADE,
    PRIMARY KEY (request_id, peer_id)
);

-- "We can help": this household's signed answers to other households' requests.
CREATE TABLE community_answer (
    request_id   TEXT PRIMARY KEY,
    origin       TEXT NOT NULL,
    data         TEXT NOT NULL,
    modified_at  TEXT NOT NULL
);

-- Requests this household passes along for its group, signature kept (intake A3).
CREATE TABLE community_relay (
    request_id   TEXT PRIMARY KEY,
    origin       TEXT NOT NULL,
    data         TEXT NOT NULL,
    relayed_on   TEXT NOT NULL
);
