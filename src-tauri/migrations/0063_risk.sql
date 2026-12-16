-- Risk (author, 2026-12-07: risk tolerance, a risk register, one Risk report and a risk-aversion
-- check, "so long as it flows organically through the steps of the app"). The household's
-- tolerance lives in household_setting (risk_tolerance, risk_case, risk_length).

-- One row per scenario the household has rated (src-tauri/src/risk).
CREATE TABLE risk_entry (
    scenario    TEXT PRIMARY KEY,
    -- FEMA, Local Mitigation Planning Handbook (2025), p. 48-49.
    likelihood  TEXT CHECK (likelihood IN ('highly_likely', 'likely', 'unlikely')),
    -- NIST SP 800-39 (2011), Task 3-1, p. 42.
    response    TEXT CHECK (response IN ('accept', 'avoid', 'mitigate', 'share', 'transfer')),
    owner_id    TEXT REFERENCES person(id) ON DELETE SET NULL,
    next_step   TEXT,
    modified_at TEXT NOT NULL
);

-- Each adult's ten lottery choices (Holt and Laury 2002, as run by Bellemare and Shearer 2006).
CREATE TABLE risk_attitude (
    person_id   TEXT PRIMARY KEY REFERENCES person(id) ON DELETE CASCADE,
    choices     TEXT NOT NULL CHECK (length(choices) = 10 AND choices NOT GLOB '*[^AB]*'),
    taken_on    TEXT NOT NULL
);
