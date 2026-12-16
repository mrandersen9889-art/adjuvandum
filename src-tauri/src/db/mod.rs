//! The encrypted database.
//!
//! `open` unlocks the SQLCipher file with the database key, checks the key was
//! right, then brings the schema up to date by running any migrations in
//! `migrations/` that this file has not seen yet. SQLite's built-in
//! `user_version` number records which migrations have already run.

use crate::crypto::DbKey;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::Serialize;
use std::path::Path;

/// Schema migrations, in order. Each runs once, inside a transaction.
const MIGRATIONS: &[&str] = &[
    include_str!("../../migrations/0001_foundation.sql"),
    include_str!("../../migrations/0002_inventory.sql"),
    include_str!("../../migrations/0003_profiles_2023.sql"),
    include_str!("../../migrations/0004_templates.sql"),
    include_str!("../../migrations/0005_readiness_goals.sql"),
    include_str!("../../migrations/0006_goal_people.sql"),
    include_str!("../../migrations/0007_rhythm.sql"),
    include_str!("../../migrations/0008_household_relations.sql"),
    include_str!("../../migrations/0009_knowledge.sql"),
    include_str!("../../migrations/0010_find_garden.sql"),
    include_str!("../../migrations/0011_skill_sync_topics.sql"),
    include_str!("../../migrations/0012_guide_coverage.sql"),
    include_str!("../../migrations/0013_people.sql"),
    include_str!("../../migrations/0014_tiers_roles.sql"),
    include_str!("../../migrations/0015_stays.sql"),
    include_str!("../../migrations/0016_test_run.sql"),
    include_str!("../../migrations/0017_goal_checkin.sql"),
    include_str!("../../migrations/0018_emergency.sql"),
    include_str!("../../migrations/0019_plan_phases.sql"),
    include_str!("../../migrations/0020_bugout.sql"),
    include_str!("../../migrations/0021_losses_repairs.sql"),
    include_str!("../../migrations/0022_gift_person.sql"),
    include_str!("../../migrations/0023_vehicles.sql"),
    include_str!("../../migrations/0024_reading_families.sql"),
    include_str!("../../migrations/0025_network_inputs.sql"),
    include_str!("../../migrations/0026_emergency_stages.sql"),
    include_str!("../../migrations/0027_snapshots.sql"),
    include_str!("../../migrations/0028_monthly_checkin.sql"),
    include_str!("../../migrations/0029_goals_smart.sql"),
    include_str!("../../migrations/0030_household_stages.sql"),
    include_str!("../../migrations/0031_complexity.sql"),
    include_str!("../../migrations/0032_social_map.sql"),
    include_str!("../../migrations/0033_careers.sql"),
    include_str!("../../migrations/0034_trust_confirmed.sql"),
    include_str!("../../migrations/0035_goal_source.sql"),
    include_str!("../../migrations/0036_shopping_medicines.sql"),
    include_str!("../../migrations/0037_own_length.sql"),
    include_str!("../../migrations/0038_community.sql"),
    include_str!("../../migrations/0039_community_simple.sql"),
    include_str!("../../migrations/0040_lent_stock.sql"),
    include_str!("../../migrations/0041_keep_kind.sql"),
    include_str!("../../migrations/0042_requests.sql"),
    include_str!("../../migrations/0043_visit.sql"),
    include_str!("../../migrations/0044_visit_inventory.sql"),
    include_str!("../../migrations/0045_exchange.sql"),
    include_str!("../../migrations/0046_table_kinds.sql"),
    include_str!("../../migrations/0047_task_source.sql"),
    include_str!("../../migrations/0048_lesson_goal.sql"),
    include_str!("../../migrations/0049_water.sql"),
    include_str!("../../migrations/0050_radio.sql"),
    include_str!("../../migrations/0051_stewardship.sql"),
    include_str!("../../migrations/0052_who_goes.sql"),
    include_str!("../../migrations/0053_money.sql"),
    include_str!("../../migrations/0054_budget.sql"),
    include_str!("../../migrations/0055_household_until.sql"),
    include_str!("../../migrations/0056_kids.sql"),
    include_str!("../../migrations/0057_received_cards.sql"),
    include_str!("../../migrations/0058_meals.sql"),
    include_str!("../../migrations/0059_stoves.sql"),
    include_str!("../../migrations/0060_stove_products.sql"),
    include_str!("../../migrations/0061_addon_packs.sql"),
    include_str!("../../migrations/0062_burners.sql"),
    include_str!("../../migrations/0063_risk.sql"),
    include_str!("../../migrations/0064_burner_setting.sql"),
    include_str!("../../migrations/0065_vehicle_reserve.sql"),
    include_str!("../../migrations/0066_plan_duties.sql"),
    include_str!("../../migrations/0067_one_availability_scale.sql"),
    include_str!("../../migrations/0068_fuel_heating.sql"),
    include_str!("../../migrations/0069_power_duty.sql"),
    include_str!("../../migrations/0070_burner_use.sql"),
    include_str!("../../migrations/0071_take_reasons.sql"),
    include_str!("../../migrations/0072_meal_tasks_to_meals.sql"),
    include_str!("../../migrations/0073_shop_added.sql"),
    include_str!("../../migrations/0074_location_use.sql"),
    include_str!("../../migrations/0075_meal_cooking.sql"),
    include_str!("../../migrations/0076_bugout_run.sql"),
];

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("The database could not be opened with this key.")]
    WrongKey,
    #[error("Database error: {0}")]
    Sql(#[from] rusqlite::Error),
}

pub fn open(path: &Path, key: &DbKey) -> Result<Connection, DbError> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    // The key must be the very first statement on a SQLCipher connection.
    conn.execute_batch(&format!("PRAGMA key = \"{}\";", key.sqlcipher_pragma_value().as_str()))?;
    // Reading the schema forces a decrypt; a wrong key fails here.
    if conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).is_err() {
        return Err(DbError::WrongKey);
    }
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = DELETE;   -- one file on disk, simple to back up
         PRAGMA secure_delete = ON;      -- overwrite deleted content
         PRAGMA temp_store = MEMORY;     -- temporary data never touches disk",
    )?;
    migrate(&conn)?;
    Ok(conn)
}

/// The schema number a fully migrated database has (backups compare against it).
pub fn schema_version() -> usize {
    MIGRATIONS.len()
}

pub fn migrate(conn: &Connection) -> Result<(), DbError> {
    let current: usize = conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        // A migration that rebuilds a table other tables point at follows
        // SQLite's own procedure (sqlite.org/lang_altertable.html, "Making
        // Other Kinds Of Table Schema Changes"): foreign keys off outside the
        // transaction, every link checked before commit, then back on.
        let rebuild = sql.contains(REBUILD_MARK);
        if rebuild {
            conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
        }
        let done = (|| -> Result<(), DbError> {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(sql)?;
            if rebuild {
                let broken: Option<String> = tx.query_row("PRAGMA foreign_key_check", [], |r| r.get(0)).optional()?;
                if let Some(table) = broken {
                    // Dropping the transaction undoes the migration.
                    return Err(DbError::Sql(rusqlite::Error::SqliteFailure(
                        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT),
                        Some(format!("migration {} left a broken link in {table}", i + 1)),
                    )));
                }
            }
            tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))?;
            tx.commit()?;
            Ok(())
        })();
        if rebuild {
            conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        }
        done?;
    }
    Ok(())
}

/// The first line of a migration that rebuilds a table (see `migrate`).
const REBUILD_MARK: &str = "-- rebuild: foreign keys off";

/// A group of changes that land together or not at all.
///
/// Built on SQLite savepoints rather than BEGIN/COMMIT because savepoints
/// nest: Create New Entry groups "add product" and "add lots", and "add lots"
/// groups its own rows too. (A plain transaction inside another fails with
/// "cannot start a transaction within a transaction".) Dropping an Atomic
/// without calling `commit` undoes everything since `begin`.
pub struct Atomic<'a> {
    conn: &'a Connection,
    done: bool,
}

impl<'a> Atomic<'a> {
    pub fn begin(conn: &'a Connection) -> rusqlite::Result<Self> {
        conn.execute_batch("SAVEPOINT adj")?;
        Ok(Atomic { conn, done: false })
    }
    pub fn commit(mut self) -> rusqlite::Result<()> {
        self.conn.execute_batch("RELEASE adj")?;
        self.done = true;
        Ok(())
    }
}

impl Drop for Atomic<'_> {
    fn drop(&mut self) {
        if !self.done {
            let _ = self.conn.execute_batch("ROLLBACK TO adj; RELEASE adj");
        }
    }
}

impl std::ops::Deref for Atomic<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.conn
    }
}

pub fn now_iso() -> String {
    let fmt = time::macros::format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]Z");
    time::OffsetDateTime::now_utc().format(fmt).unwrap_or_default()
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn log_change(conn: &Connection, entity: &str, entity_id: Option<&str>, action: &str, summary: &str) -> Result<(), DbError> {
    conn.execute(
        "INSERT INTO change_log (id, occurred_at, entity, entity_id, action, summary) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![new_id(), now_iso(), entity, entity_id, action, summary],
    )?;
    Ok(())
}

/// First-time setup: stamp the new database with a household ID.
pub fn initialize(conn: &Connection) -> Result<(), DbError> {
    let tx = Atomic::begin(conn)?;
    tx.execute("INSERT OR IGNORE INTO app_meta (key, value) VALUES ('household_id', ?1)", [new_id()])?;
    tx.execute("INSERT OR IGNORE INTO app_meta (key, value) VALUES ('created_at', ?1)", [now_iso()])?;
    log_change(&tx, "security", None, "created", "Encrypted database created; PIN and recovery key set")?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Serialize, Clone)]
pub struct ChangeRow {
    pub occurred_at: String,
    pub entity: String,
    pub entity_id: Option<String>,
    pub action: String,
    pub summary: String,
}

pub fn change_log(conn: &Connection, limit: Option<u32>) -> Result<Vec<ChangeRow>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT occurred_at, entity, entity_id, action, summary FROM change_log
         ORDER BY occurred_at DESC, rowid DESC LIMIT ?1",
    )?;
    let rows = stmt
        .query_map([limit.map(i64::from).unwrap_or(-1)], |r| {
            Ok(ChangeRow { occurred_at: r.get(0)?, entity: r.get(1)?, entity_id: r.get(2)?, action: r.get(3)?, summary: r.get(4)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_file_is_unreadable_without_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        let key = DbKey::generate().unwrap();
        {
            let conn = open(&path, &key).unwrap();
            initialize(&conn).unwrap();
            log_change(&conn, "test", None, "created", "Secret pantry note: 40 cans of beans").unwrap();
        }

        // 1. The raw bytes carry neither SQLite's plain header nor our text.
        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.starts_with(b"SQLite format 3"), "file must not be plain SQLite");
        let needle = b"pantry note";
        assert!(!bytes.windows(needle.len()).any(|w| w == needle), "plaintext leaked to disk");

        // 2. Opening with no key, as any SQLite tool would, fails.
        let plain = Connection::open(&path).unwrap();
        assert!(plain.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).is_err());

        // 3. Opening with a different key fails.
        let wrong = DbKey::generate().unwrap();
        assert!(matches!(open(&path, &wrong), Err(DbError::WrongKey)));

        // 4. The right key reads it back.
        let conn = open(&path, &key).unwrap();
        let rows = change_log(&conn, None).unwrap();
        assert!(rows.iter().any(|r| r.summary.contains("40 cans")));
    }

    #[test]
    fn migrations_run_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.db");
        let key = DbKey::generate().unwrap();
        let conn = open(&path, &key).unwrap();
        migrate(&conn).unwrap(); // running again is harmless
        let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v as usize, MIGRATIONS.len());
    }

    #[test]
    fn own_length_migration_keeps_saved_runs_and_their_reviews() {
        // A database from before batch G: a saved run with a review that points at it.
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        for sql in &MIGRATIONS[..36] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            "INSERT INTO test_run (id, scenario, duration, duration_days, run_on, result, created_at, modified_at)
               VALUES ('r1', 'power_outage', 'likely', 3, '2026-11-01', '{}', 't', 't');
             INSERT INTO after_action (id, run_id, kind, on_date, what_happened, created_at, modified_at)
               VALUES ('a1', 'r1', 'test_run', '2026-11-01', 'Ran it', 't', 't');
             PRAGMA user_version = 36;",
        )
        .unwrap();
        migrate(&conn).unwrap();
        let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
        assert_eq!(fk, 1, "foreign keys are back on");
        let kept: (String, String) = conn
            .query_row("SELECT t.duration, a.what_happened FROM after_action a JOIN test_run t ON t.id = a.run_id", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(kept, ("likely".into(), "Ran it".into()));
        assert!(conn.query_row("PRAGMA foreign_key_check", [], |_| Ok(())).optional().unwrap().is_none());
        // Its own length is now allowed; nonsense still is not.
        let add = |d: &str| {
            conn.execute(
                "INSERT INTO test_run (id, scenario, duration, duration_days, run_on, result, created_at, modified_at) VALUES (?1, 'x', ?1, 1, 'd', '{}', 't', 't')",
                [d],
            )
        };
        assert!(add("45").is_ok() && add("730").is_ok() && add("1").is_ok());
        for wrong in ["0", "731", "4x", "-3", "forever", "045"] {
            assert!(add(wrong).is_err(), "{wrong} is not a length");
        }
    }

    #[test]
    fn timestamps_are_iso() {
        let t = now_iso();
        assert_eq!(t.len(), 20);
        assert_eq!(&t[4..5], "-");
        assert!(t.ends_with('Z'));
    }
}
