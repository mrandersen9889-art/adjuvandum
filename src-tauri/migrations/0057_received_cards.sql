-- Review finding 6 (author, 2026-12-04): household cards received from other households are kept
-- here, inside the encrypted database, not as plain files in the Community Sharing folder.
-- A card holds only the other household's chosen name, group and public keys, signed.
CREATE TABLE community_card (
    id          TEXT PRIMARY KEY,   -- their household id
    name        TEXT NOT NULL,
    card        TEXT NOT NULL,      -- the signed card, as received
    received_on TEXT NOT NULL
);
