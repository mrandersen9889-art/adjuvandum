//! The grab list, for the Bug out screen (bug-out part B; docs/bugout-design.md, round 3):
//! everything that leaves with the household (whole kits, and items marked "Grab when
//! leaving"), sorted into tiers by time to leave, each with who grabs or carries it.
//!   Grab first: the 5 P's (Pills, Papers, Pets, Pictures, Personal computers) [source 4]
//!   Then:       the secondary items (flashlight, radio, first aid, water, food ...) [source 4]
//!   If time allows: everything else
//! The household sets its own time target for each tier (no agency gives minutes); the last
//! evacuation drill shows how long leaving really took.

use super::{bad, kits, label_weight_g, unit_weight_g};
use crate::db::{self, now_iso};
use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const TIERS: &[(&str, &str, &str)] = &[
    ("first", "Grab first", "The 5 P's: Pills (prescriptions), Papers, Pets, Pictures (irreplaceable photos), Personal computers."),
    ("then", "Then", "Flashlight, radio, first aid, glasses, water, food, hygiene, clothes, sleeping bags, computer backups."),
    ("if_time", "If time allows", "Everything else worth taking."),
];

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GrabRow {
    /// "kit" (a whole kit) or "item" (marked "Grab when leaving").
    pub kind: String,
    pub id: String,
    pub name: String,
    /// Where it is kept.
    pub place: Option<String>,
    pub tier: Option<String>,
    pub who_id: Option<String>,
    pub who: Option<String>,
    pub weight_g: Option<f64>,
    /// For a kit: how many different items it holds.
    pub contents: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Targets {
    /// Minutes to be out the door with each tier, set by the household.
    pub first: Option<f64>,
    pub then: Option<f64>,
    pub if_time: Option<f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LastDrill {
    pub name: String,
    pub done_at: String,
    pub minutes: Option<f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GrabList {
    pub rows: Vec<GrabRow>,
    pub tiers: Vec<(String, String, String)>,
    pub targets: Targets,
    /// The last logged drill of the evacuation plan, if any.
    pub last_drill: Option<LastDrill>,
}

pub fn grab_list(conn: &Connection) -> Result<GrabList, InvError> {
    let mut rows = vec![];
    for k in kits(conn)? {
        rows.push(GrabRow {
            kind: "kit".into(),
            contents: k.items.len(),
            weight_g: Some(k.weight_g),
            id: k.id,
            name: k.name,
            place: k.kept_in_path,
            tier: k.tier,
            who_id: k.carrier_id,
            who: k.carrier,
        });
    }
    let mut stmt = conn.prepare(
        "SELECT p.id, COALESCE(p.brand || ' ', '') || p.name, p.grab_tier, p.grabber_id, g.name, p.weight_g, p.volume_ml, p.liquid, p.density_g_ml, p.attributes,
                (SELECT group_concat(DISTINCT lo.name) FROM lot_on_hand h JOIN location lo ON lo.id = h.location_id WHERE h.product_id = p.id AND h.on_hand > 1e-9)
         FROM product p LEFT JOIN person g ON g.id = p.grabber_id WHERE p.deleted = 0 AND p.grab = 1 ORDER BY 2",
    )?;
    let items = stmt.query_map([], |r| {
        let (w, v, liq, d): (Option<f64>, Option<f64>, Option<String>, Option<f64>) = (r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?);
        let attrs: String = r.get(9)?;
        Ok(GrabRow {
            kind: "item".into(),
            id: r.get(0)?,
            name: r.get(1)?,
            tier: r.get(2)?,
            who_id: r.get(3)?,
            who: r.get(4)?,
            weight_g: unit_weight_g(w, v, liq.as_deref(), d).or_else(|| label_weight_g(&attrs)),
            place: r.get(10)?,
            contents: 0,
        })
    })?;
    for i in items {
        rows.push(i?);
    }
    let targets: Targets = conn
        .query_row("SELECT value FROM household_setting WHERE key = 'grab_targets'", [], |r| r.get::<_, String>(0))
        .optional()?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let last_drill = conn
        .query_row(
            "SELECT d.name, l.done_at, l.minutes FROM drill_log l JOIN drill d ON d.id = l.drill_id
             JOIN emergency_plan p ON p.id = d.plan_id
             WHERE l.deleted = 0 AND d.deleted = 0 AND p.event = 'evacuation' ORDER BY l.done_at DESC LIMIT 1",
            [],
            |r| Ok(LastDrill { name: r.get(0)?, done_at: r.get(1)?, minutes: r.get(2)? }),
        )
        .optional()?;
    Ok(GrabList { rows, tiers: TIERS.iter().map(|(k, l, h)| (k.to_string(), l.to_string(), h.to_string())).collect(), targets, last_drill })
}

#[derive(Debug, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SortRow {
    pub kind: String,
    pub id: String,
    pub tier: Option<String>,
    pub who_id: Option<String>,
}

/// Save the sorting of the whole grab list at once: each row's tier and who grabs or carries it.
pub fn sort_grab(conn: &Connection, rows: &[SortRow], targets: &Targets) -> Result<(), InvError> {
    for t in [targets.first, targets.then, targets.if_time].into_iter().flatten() {
        if t < 0.0 {
            return Err(bad("A time target can't be negative."));
        }
    }
    let tx = db::Atomic::begin(conn)?;
    let now = now_iso();
    for r in rows {
        if let Some(t) = &r.tier {
            if !TIERS.iter().any(|x| x.0 == t) {
                return Err(bad("Tier is Grab first, Then, or If time allows."));
            }
        }
        if let Some(p) = &r.who_id {
            let n: i64 = tx.query_row("SELECT count(*) FROM person WHERE id = ?1 AND deleted = 0", [p], |x| x.get(0))?;
            if n == 0 {
                return Err(bad("That person is no longer saved."));
            }
        }
        let n = match r.kind.as_str() {
            "kit" => tx.execute("UPDATE kit SET tier = ?2, carrier_id = ?3, modified_at = ?4 WHERE id = ?1 AND deleted = 0", params![r.id, r.tier, r.who_id, now])?,
            "item" => tx.execute(
                "UPDATE product SET grab_tier = ?2, grabber_id = ?3, modified_at = ?4 WHERE id = ?1 AND deleted = 0 AND grab = 1",
                params![r.id, r.tier, r.who_id, now],
            )?,
            _ => return Err(bad("Unknown row.")),
        };
        if n == 0 {
            return Err(bad("Something on the list is no longer saved."));
        }
    }
    tx.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES ('grab_targets', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![serde_json::to_string(targets).unwrap(), now],
    )?;
    db::log_change(&tx, "kit", None, "sorted", "Grab list sorted")?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bugout::{save_kit, set_grab, GrabInput, KitInput};
    use crate::crypto::DbKey;
    use crate::household::{self, PersonInput};
    use crate::inventory::{create_entry, ProductInput};

    #[test]
    fn the_grab_list_holds_kits_and_grab_items_sorted_by_tier_with_targets() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &DbKey::generate().unwrap()).unwrap();
        crate::templates::sync(&c).unwrap();
        let jacob = household::save(&c, None, &PersonInput { name: "Jacob".into(), ..Default::default() }, "2026-11-20").unwrap();
        let kate = household::save(&c, None, &PersonInput { name: "Kaia".into(), ..Default::default() }, "2026-11-20").unwrap();
        let bag = save_kit(&c, None, &KitInput { kind: "go_bag".into(), owner_id: Some(jacob.clone()), carrier_id: Some(jacob.clone()), ..Default::default() }).unwrap();
        let meds = create_entry(&c, &ProductInput { name: "Daily medicine".into(), category_id: "ca000000-0000-4000-8000-000000000002".into(), ..Default::default() }, None, &[]).unwrap();
        set_grab(&c, &meds, &GrabInput { grab: true, tier: None, grabber_id: None }).unwrap();

        let g = grab_list(&c).unwrap();
        assert_eq!(g.rows.len(), 2);
        assert!(g.rows.iter().all(|r| r.tier.is_none()), "nothing sorted yet");
        assert_eq!(g.tiers[0].1, "Grab first");
        // Sort both at once, with time targets.
        sort_grab(
            &c,
            &[
                SortRow { kind: "item".into(), id: meds.clone(), tier: Some("first".into()), who_id: Some(kate.clone()) },
                SortRow { kind: "kit".into(), id: bag.clone(), tier: Some("then".into()), who_id: Some(jacob) },
            ],
            &Targets { first: Some(5.0), then: Some(15.0), if_time: Some(60.0) },
        )
        .unwrap();
        let g = grab_list(&c).unwrap();
        let m = g.rows.iter().find(|r| r.id == meds).unwrap();
        assert_eq!((m.tier.as_deref(), m.who.as_deref()), (Some("first"), Some("Kaia")));
        assert_eq!(g.rows.iter().find(|r| r.id == bag).unwrap().tier.as_deref(), Some("then"));
        assert_eq!(g.targets.first, Some(5.0));
        assert!(sort_grab(&c, &[SortRow { kind: "item".into(), id: meds, tier: Some("whenever".into()), who_id: None }], &Targets::default()).is_err());
    }
}
