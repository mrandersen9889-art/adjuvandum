-- Inventory › Radio (author, 2026-11-30): the frequencies around home, filtered by the radios we have.
-- See src-tauri/src/radio/mod.rs. The channel plans (FRS, GMRS, MURS, CB, marine, NOAA, aviation
-- emergency, ham calling) are built in; what is local comes from a download the household starts
-- with a button (the one exception to "fully offline", decided by the author 2026-11-30).

-- Our radios: what each can hear and what it can talk on (services, as JSON arrays of keys).
CREATE TABLE radio_gear (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    hears        TEXT NOT NULL DEFAULT '[]',
    talks        TEXT NOT NULL DEFAULT '[]',
    antenna      TEXT,
    notes        TEXT,
    created_at   TEXT NOT NULL,
    modified_at  TEXT NOT NULL,
    deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

-- What the last download found near home (replaced as a whole on each download).
CREATE TABLE radio_station (
    id           TEXT PRIMARY KEY,
    -- 'noaa' (weather radio transmitter) or 'aviation' (an airport frequency).
    service      TEXT NOT NULL,
    freq_mhz     REAL NOT NULL,
    -- "KXI82 Omaha", "OMA Eppley Airfield"
    label        TEXT NOT NULL,
    -- What it is for: "Weather and hazard alerts", "Tower", "CTAF"...
    purpose      TEXT NOT NULL,
    distance_mi  REAL,
    -- Transmitter power, status, the remarks: in words.
    notes        TEXT
);

-- The counties of the home state with their SAME codes and the transmitters that cover them,
-- so the household can pick its own county (the SAME code a weather radio is set to).
CREATE TABLE radio_county (
    same         TEXT NOT NULL,
    county       TEXT NOT NULL,
    state        TEXT NOT NULL,
    -- "KXI82 162.400 (Omaha); WXL68 162.475 (Lincoln)"
    transmitters TEXT NOT NULL,
    PRIMARY KEY (same, transmitters)
);

-- Frequencies the household adds itself: ham repeaters, a neighbor's channel, the CERT net.
CREATE TABLE radio_custom (
    id           TEXT PRIMARY KEY,
    service      TEXT NOT NULL,
    freq_mhz     REAL NOT NULL,
    label        TEXT NOT NULL,
    -- Repeater offset and tone, a net's day and time...
    notes        TEXT,
    created_at   TEXT NOT NULL,
    modified_at  TEXT NOT NULL,
    deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
