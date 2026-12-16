use super::*;
use crate::crypto::{new_recovery_key, DbKey, KdfParams, KeyFile};
use crate::db;
use crate::vault::{AttemptError, Vault};

/// A household on disk: an encrypted, fully migrated database with one change logged.
fn household() -> (tempfile::TempDir, Vault, DbKey, String) {
    let dir = tempfile::tempdir().unwrap();
    let v = Vault::new(dir.path().join("app")).unwrap();
    let key = DbKey::generate().unwrap();
    let rec = new_recovery_key().unwrap().to_string();
    {
        let c = db::open(&v.db_path(), &key).unwrap();
        db::initialize(&c).unwrap();
        db::log_change(&c, "test", None, "created", "Something the household entered").unwrap();
    }
    v.write_keys(&KeyFile::create(&key, "goodpin123", &rec, KdfParams::TEST, KdfParams::TEST).unwrap()).unwrap();
    (dir, v, key, rec)
}

fn make(dir: &tempfile::TempDir, v: &Vault) -> PathBuf {
    let out = dir.path().join("stick").join("household.adjbackup");
    fs::create_dir_all(out.parent().unwrap()).unwrap();
    write(&out, &v.db_path(), &v.read_keys().unwrap(), db::schema_version(), "2026-12-02T15:00:00Z", "0.1.0").unwrap();
    out
}

#[test]
fn a_backup_opens_with_the_recovery_key_and_passes_every_check() {
    let (dir, v, _key, rec) = household();
    let file = make(&dir, &v);
    let opened = read(&file).unwrap();
    assert_eq!(opened.header.made, "2026-12-02T15:00:00Z");
    let key = v.attempt_with(1, &opened.header.keys, |kf| kf.unlock_with_recovery(&rec)).unwrap();
    let s = inspect(&opened, &key, &v.dir().join("drill.scratch"), db::schema_version()).unwrap();
    assert!(s.sound);
    assert_eq!(s.schema, "same");
    assert!(s.last_change.is_some());
    assert!(!v.dir().join("drill.scratch").exists(), "the scratch copy is removed");
}

#[test]
fn the_file_holds_nothing_readable() {
    let (dir, v, _key, _rec) = household();
    let bytes = fs::read(make(&dir, &v)).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains("Something the household entered"));
    assert!(!text.contains("SQLite format 3"), "the database is the encrypted file, not a plain one");
}

#[test]
fn a_damaged_or_cut_short_file_is_refused() {
    let (dir, v, _key, _rec) = household();
    let file = make(&dir, &v);
    let mut bytes = fs::read(&file).unwrap();
    let n = bytes.len();
    bytes[n - 100] ^= 0xff;
    fs::write(&file, &bytes).unwrap();
    assert!(matches!(read(&file), Err(BackupError::Damaged)));
    fs::write(&file, &bytes[..n / 2]).unwrap();
    assert!(matches!(read(&file), Err(BackupError::Damaged)));
    fs::write(&file, b"hello").unwrap();
    assert!(matches!(read(&file), Err(BackupError::NotABackup)));
}

#[test]
fn a_wrong_recovery_key_counts_toward_the_lockout() {
    let (dir, v, _key, _rec) = household();
    let opened = read(&make(&dir, &v)).unwrap();
    let other = new_recovery_key().unwrap().to_string();
    let r = v.attempt_with(1, &opened.header.keys, |kf| kf.unlock_with_recovery(&other));
    assert!(matches!(r, Err(AttemptError::Wrong(4))));
    assert_eq!(v.read_lockout().failed, 1);
}

#[test]
fn restoring_keeps_the_replaced_data_and_opens_with_the_new_pin() {
    let (dir, v, key, rec) = household();
    let file = make(&dir, &v);
    // Later the live data changes; then the household restores the older backup.
    {
        let c = db::open(&v.db_path(), &key).unwrap();
        db::log_change(&c, "test", None, "created", "Entered after the backup").unwrap();
    }
    let opened = read(&file).unwrap();
    let k = v.attempt_with(1, &opened.header.keys, |kf| kf.unlock_with_recovery(&rec)).unwrap();
    let mut keys = opened.header.keys.clone();
    keys.set_pin(&k, "brandnewpin", KdfParams::TEST).unwrap();
    put_in_place(&v, &opened, &keys, "2026-12-02T16:00:00Z").unwrap();

    let kept = before_restore_dir(&v.backups_dir());
    assert!(kept.join("2026-12-02T16-00-00Z.db").is_file());
    assert!(kept.join("2026-12-02T16-00-00Z.keys.json").is_file());

    let k2 = v.attempt(2, |kf| kf.unlock_with_pin("brandnewpin")).unwrap();
    let c = db::open(&v.db_path(), &k2).unwrap();
    let after: i64 = c.query_row("SELECT count(*) FROM change_log WHERE summary = 'Entered after the backup'", [], |r| r.get(0)).unwrap();
    assert_eq!(after, 0, "the restored data is the backup's");
    assert!(v.attempt(3, |kf| kf.unlock_with_pin("goodpin123")).is_err(), "the old PIN no longer opens it");
}

#[test]
fn restoring_onto_a_clean_computer_works() {
    let (dir, v, _key, rec) = household();
    let opened = read(&make(&dir, &v)).unwrap();
    let clean = Vault::new(dir.path().join("new-laptop")).unwrap();
    assert!(!clean.is_set_up());
    let k = clean.attempt_with(1, &opened.header.keys, |kf| kf.unlock_with_recovery(&rec)).unwrap();
    let mut keys = opened.header.keys.clone();
    keys.set_pin(&k, "brandnewpin", KdfParams::TEST).unwrap();
    put_in_place(&clean, &opened, &keys, "2026-12-02T16:00:00Z").unwrap();
    assert!(clean.is_set_up());
    assert!(!before_restore_dir(&clean.backups_dir()).exists(), "nothing to keep on a clean computer");
    let k2 = clean.attempt(2, |kf| kf.unlock_with_pin("brandnewpin")).unwrap();
    assert!(db::open(&clean.db_path(), &k2).is_ok());
}

#[test]
fn a_session_close_copy_can_be_checked_too() {
    let (_dir, v, _key, rec) = household();
    let copy = v.backup("2026-12-02T09:38:43Z").unwrap();
    let opened = read(&copy).unwrap();
    assert_eq!(opened.header.made, "2026-12-02T09:38:43Z");
    let k = v.attempt_with(1, &opened.header.keys, |kf| kf.unlock_with_recovery(&rec)).unwrap();
    assert!(inspect(&opened, &k, &v.dir().join("drill.scratch"), db::schema_version()).unwrap().sound);
}

#[test]
fn a_newer_schema_is_named() {
    let (dir, v, _key, rec) = household();
    let opened = read(&make(&dir, &v)).unwrap();
    let k = v.attempt_with(1, &opened.header.keys, |kf| kf.unlock_with_recovery(&rec)).unwrap();
    let s = inspect(&opened, &k, &v.dir().join("drill.scratch"), db::schema_version() - 1).unwrap();
    assert_eq!(s.schema, "newer");
}

#[test]
fn same_drive_compares_drive_letters() {
    assert!(same_drive(Path::new(r"C:\Users\a\x.adjbackup"), Path::new(r"c:\Users\a\AppData")));
    assert!(!same_drive(Path::new(r"E:\x.adjbackup"), Path::new(r"C:\Users\a\AppData")));
}

#[test]
fn replaced_data_is_listed_named_and_can_be_brought_back_with_its_old_pin() {
    let (dir, v, key, rec) = household();
    {
        let c = db::open(&v.db_path(), &key).unwrap();
        c.execute("INSERT INTO community_self (id, household_id, name, seed, created_at, modified_at) VALUES (1, 'h1', 'Testy Family', x'00', 'now', 'now')", []).unwrap();
    }
    // Another household's backup replaces Testy Family.
    let other = {
        let o = Vault::new(dir.path().join("other")).unwrap();
        let k = DbKey::generate().unwrap();
        let c = db::open(&o.db_path(), &k).unwrap();
        db::initialize(&c).unwrap();
        drop(c);
        o.write_keys(&KeyFile::create(&k, "otherpin99", &rec, KdfParams::TEST, KdfParams::TEST).unwrap()).unwrap();
        make(&dir, &o)
    };
    let opened = read(&other).unwrap();
    let k = v.attempt_with(1, &opened.header.keys, |kf| kf.unlock_with_recovery(&rec)).unwrap();
    put_in_place(&v, &opened, &opened.header.keys.clone(), "2026-12-03T15:00:00Z").unwrap();
    drop(k);

    let kept = kept_copies(&v.backups_dir());
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].stamp, "2026-12-03T15-00-00Z");
    assert_eq!(kept[0].replaced, "2026-12-03T15:00:00Z");
    assert!(kept_path(&v.backups_dir(), "../keys").is_err(), "only plain names in before-restore");

    // The kept copy opens with Testy Family's old PIN and says whose it is.
    let back = read(&kept_path(&v.backups_dir(), &kept[0].stamp).unwrap()).unwrap();
    let old = v.attempt_with(2, &back.header.keys, |kf| kf.unlock_with_pin("goodpin123")).unwrap();
    let s = inspect(&back, &old, &v.dir().join("preview.scratch"), db::schema_version()).unwrap();
    assert_eq!(s.household.as_deref(), Some("Testy Family"));

    // Bring it back: the other household is kept in its turn, and the old PIN opens Testy Family.
    put_in_place(&v, &back, &back.header.keys.clone(), "2026-12-03T16:00:00Z").unwrap();
    forget_kept(&v.backups_dir(), &kept[0].stamp).unwrap();
    let now = kept_copies(&v.backups_dir());
    assert_eq!(now.len(), 1);
    assert_eq!(now[0].stamp, "2026-12-03T16-00-00Z");
    let k2 = v.attempt(3, |kf| kf.unlock_with_pin("goodpin123")).unwrap();
    let c = db::open(&v.db_path(), &k2).unwrap();
    let name: String = c.query_row("SELECT name FROM community_self", [], |r| r.get(0)).unwrap();
    assert_eq!(name, "Testy Family");
}
