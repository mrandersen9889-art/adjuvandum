-- Phase 3: Rhythm.
--
--   reminder_ack    what the household did with a reminder: marked done, or
--                   snoozed (until a date, with a reason). Reminders themselves
--                   are worked out fresh each time the app opens, like readiness;
--                   only these decisions are stored. Snoozes are never erased,
--                   so a repeated snooze shows in reports (rule beating).
--   task_template   a reusable activity (meal, maintenance, project, drill,
--     task_line     routine) and what it draws down: consumables leave stock,
--   task_run          durable items log hours or uses. A run records planned
--     task_run_line   and actual amounts; the variance refines the template.
--   wear_log        hours or uses logged against a durable item.
--   gift            the compassion budget's record: goods, skills and time,
--                   or money given, to whom, and who approved gifts from surplus.
--
-- Plus: person.head_of_household (heads approve gifts from surplus), and
-- stock_reduction.gift_id so a donation knows which gift it was.
-- All new tables are sync-ready (id, created_at, modified_at, deleted).

ALTER TABLE person ADD COLUMN head_of_household INTEGER NOT NULL DEFAULT 0 CHECK (head_of_household IN (0, 1));

CREATE TABLE reminder_ack (
  id           TEXT PRIMARY KEY,
  reminder_key TEXT NOT NULL,       -- e.g. 'rotation:4', 'seasonal:fall:2026', 'expired:<lot id>'
  title        TEXT NOT NULL,       -- the reminder's wording at the time, for reports
  tier         TEXT NOT NULL CHECK (tier IN ('critical', 'warning', 'info')),
  action       TEXT NOT NULL CHECK (action IN ('done', 'snooze')),
  on_date      TEXT NOT NULL,
  until        TEXT,                -- snoozes only
  reason       TEXT,                -- snoozes only, required there
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX reminder_ack_by_key ON reminder_ack(reminder_key);

CREATE TABLE task_template (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  kind        TEXT NOT NULL CHECK (kind IN ('meal', 'maintenance', 'project', 'drill', 'routine')),
  notes       TEXT,
  every_days  INTEGER CHECK (every_days > 0),   -- recurring tasks only
  next_due    TEXT,                            -- recurring tasks only
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE task_line (
  id          TEXT PRIMARY KEY,
  task_id     TEXT NOT NULL REFERENCES task_template(id),
  product_id  TEXT NOT NULL REFERENCES product(id),
  mode        TEXT NOT NULL CHECK (mode IN ('consume', 'wear')),
  planned     REAL NOT NULL CHECK (planned >= 0),  -- consume: in the product's use unit; wear: hours or uses
  wear_unit   TEXT CHECK (wear_unit IN ('hours', 'uses')),
  position    INTEGER NOT NULL DEFAULT 0,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX task_line_by_task ON task_line(task_id);

CREATE TABLE task_run (
  id          TEXT PRIMARY KEY,
  task_id     TEXT NOT NULL REFERENCES task_template(id),
  run_on      TEXT NOT NULL,
  notes       TEXT,
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE task_run_line (
  id          TEXT PRIMARY KEY,
  run_id      TEXT NOT NULL REFERENCES task_run(id),
  line_id     TEXT NOT NULL REFERENCES task_line(id),
  planned     REAL NOT NULL,
  actual      REAL NOT NULL CHECK (actual >= 0),
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX task_run_line_by_line ON task_run_line(line_id);

CREATE TABLE wear_log (
  id          TEXT PRIMARY KEY,
  product_id  TEXT NOT NULL REFERENCES product(id),
  amount      REAL NOT NULL CHECK (amount > 0),
  unit        TEXT NOT NULL CHECK (unit IN ('hours', 'uses')),
  on_date     TEXT NOT NULL,
  run_id      TEXT REFERENCES task_run(id),
  created_at  TEXT NOT NULL,
  modified_at TEXT NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

CREATE TABLE gift (
  id           TEXT PRIMARY KEY,
  given_on     TEXT NOT NULL,
  recipient    TEXT NOT NULL,
  circle_id    TEXT REFERENCES circle(id),
  kind         TEXT NOT NULL CHECK (kind IN ('near_expiry', 'surplus', 'reserve', 'skill', 'money')),
  product_id   TEXT REFERENCES product(id),
  lot_id       TEXT REFERENCES lot(id),
  quantity     REAL CHECK (quantity > 0),       -- goods, in containers
  hours        REAL CHECK (hours > 0),          -- skills and time
  amount_usd   REAL CHECK (amount_usd > 0),     -- money
  description  TEXT,
  status       TEXT NOT NULL CHECK (status IN ('pending', 'given', 'declined')),
  approved_by  TEXT REFERENCES person(id),
  approved_on  TEXT,
  created_at   TEXT NOT NULL,
  modified_at  TEXT NOT NULL,
  deleted      INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);

ALTER TABLE stock_reduction ADD COLUMN gift_id TEXT REFERENCES gift(id);
