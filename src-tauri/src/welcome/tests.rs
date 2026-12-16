use super::*;
use crate::crypto::DbKey;

fn fresh() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let c = db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
    (dir, c)
}

#[test]
fn major_versions_follow_semantic_versioning() {
    assert_eq!(major_of("0.1.0"), "0.1");
    assert_eq!(major_of("0.1.7"), "0.1");
    assert_eq!(major_of("0.2.0"), "0.2");
    assert_eq!(major_of("1.4.2"), "1");
    assert_eq!(major_of("2.0.0"), "2");
}

#[test]
fn understandings_are_asked_first_and_again_after_a_major_update() {
    let (_d, c) = fresh();
    let s = state(&c, "0.1.0").unwrap();
    assert!(s.needed);
    assert_eq!(s.reason.as_deref(), Some("first"));
    assert!(s.understandings.iter().any(|u| u.key == "stockpile"));
    // The Terms of Use as outlined: no warranty, own risk, laws, children, dated data, vendors.
    for k in ["as_is", "own_risk", "laws", "children", "data_dated", "vendors", "library", "dosing", "foraging", "pin_key", "not_advice", "power"] {
        assert!(s.understandings.iter().any(|u| u.key == k), "{k}");
    }
    assert!(s.understandings.iter().all(|u| !u.group.is_empty()));
    // All must be ticked.
    assert!(acknowledge(&c, "0.1.0", &["stockpile".into()]).is_err());
    let all: Vec<String> = UNDERSTANDINGS.iter().map(|(k, _, _)| k.to_string()).collect();
    acknowledge(&c, "0.1.0", &all).unwrap();
    assert!(!state(&c, "0.1.0").unwrap().needed);
    // A patch is not major; a minor below 1.0 is, and so is 1.0.
    assert!(!state(&c, "0.1.5").unwrap().needed);
    let up = state(&c, "0.2.0").unwrap();
    assert!(up.needed);
    assert_eq!(up.reason.as_deref(), Some("update"));
    assert_eq!(up.acknowledged_version.as_deref(), Some("0.1.0"));
    acknowledge(&c, "0.2.0", &all).unwrap();
    assert!(state(&c, "1.0.0").unwrap().needed);
    acknowledge(&c, "1.0.0", &all).unwrap();
    review(&c).unwrap();
    assert!(state(&c, "1.0.0").unwrap().needed, "Settings can show it again");
}

/// Review finding 5: when a statement's wording changes (here, an acknowledgment saved before
/// the fingerprint existed, or with another wording), the household is asked again.
#[test]
fn changed_wording_is_asked_again() {
    let (_d, c) = fresh();
    let all: Vec<String> = UNDERSTANDINGS.iter().map(|(k, _, _)| k.to_string()).collect();
    acknowledge(&c, "0.1.0", &all).unwrap();
    assert!(!state(&c, "0.1.0").unwrap().needed);
    for old in [
        serde_json::json!({ "version": "0.1.0", "on": "2026-12-01T00:00:00Z", "keys": all }),
        serde_json::json!({ "version": "0.1.0", "on": "2026-12-01T00:00:00Z", "keys": all, "terms": "older wording" }),
    ] {
        c.execute("UPDATE household_setting SET value = ?1 WHERE key = 'acknowledged'", [old.to_string()]).unwrap();
        let s = state(&c, "0.1.0").unwrap();
        assert!(s.needed);
        assert_eq!(s.reason.as_deref(), Some("changed"));
    }
    acknowledge(&c, "0.1.0", &all).unwrap();
    assert!(!state(&c, "0.1.0").unwrap().needed);
}

/// Review finding 5: the Terms name the same three buttons as Privacy, and the coffee link.
#[test]
fn terms_name_every_button_that_reaches_the_internet() {
    let t = UNDERSTANDINGS.iter().find(|(k, _, _)| *k == "updates_manual").unwrap().2;
    for b in ["Check for newer data", "Download radio data for this address", "Save radio files to a stick", "Buy me a coffee"] {
        assert!(t.contains(b), "{b}");
    }
    assert!(t.contains("one of three buttons"));
}
