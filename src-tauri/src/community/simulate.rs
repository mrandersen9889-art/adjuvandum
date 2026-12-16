//! The village simulation (Monte Carlo; intake E17, Complexity batch H).
//!
//! ```text
//!  each household: days per lifeline (what it already shares) + how many people
//!  each run:  length of the emergency  ~ triangular(short, likely, long)      the scenario's three lengths
//!             real days per lifeline   ~ planned days × triangular(0.7, 1, 1.15)  use runs faster under stress
//!  alone:     a household lasts if every lifeline lasts the length
//!  together:  each keeps its own need for the whole length first (subsidiarity),
//!             then what is left over is shared out in proportion to need (solidarity),
//!             for the lifelines one household can hand to another: food, water and shelter; energy (fuel)
//!  2,000 runs ─► chance each household lasts, alone and together; who runs out first, and on what
//! ```
//!
//! It takes no more data than households already share: days per lifeline and a head count.
//! The runs are seeded from the day, so the same day gives the same figures.

use serde::Serialize;
use std::collections::BTreeMap;

pub const RUNS: usize = 2000;
/// Use under stress: up to 30% faster than planned, or 15% slower; most often as planned.
pub const USE_LOW: f64 = 0.7;
pub const USE_MODE: f64 = 1.0;
pub const USE_HIGH: f64 = 1.15;
/// Lifelines whose supplies one household can hand to another.
pub const POOLED: &[&str] = &["food_water_shelter", "energy"];
/// Average U.S. household size, used when a household has not shared its head count
/// (U.S. Census Bureau, America's Families and Living Arrangements: 2023, table AVG1).
pub const AVG_HOUSEHOLD: f64 = 2.5;

#[derive(Debug, Clone, PartialEq)]
pub struct SimHouse {
    pub name: String,
    pub people: f64,
    /// Lifeline id → planned days (measured lifelines only).
    pub days: BTreeMap<String, f64>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HouseOutcome {
    pub name: String,
    /// Share of runs (0-1) in which the household lasts the whole emergency on its own.
    pub alone: f64,
    /// The same, with neighbors' leftovers shared.
    pub together: f64,
    /// Median day the first lifeline fails, alone (None = it never fails in most runs).
    pub median_first_day: Option<f64>,
    /// The lifeline that fails first most often, alone.
    pub first_lifeline: Option<String>,
    /// Share of runs in which this household had something left over to give.
    pub gives: f64,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub runs: usize,
    pub houses: Vec<HouseOutcome>,
    /// Average number of households lasting the whole emergency, alone and together.
    pub lasting_alone: f64,
    pub lasting_together: f64,
}

/// SplitMix64: small, fast, and the same everywhere, so the report is repeatable.
pub struct Rng(u64);

impl Rng {
    pub fn seeded(text: &str) -> Rng {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in text.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        Rng(h)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Triangular(low, mode, high).
    pub fn tri(&mut self, low: f64, mode: f64, high: f64) -> f64 {
        if high <= low {
            return low;
        }
        let u = self.unit();
        let c = (mode - low) / (high - low);
        if u < c {
            low + (u * (high - low) * (mode - low)).sqrt()
        } else {
            high - ((1.0 - u) * (high - low) * (high - mode)).sqrt()
        }
    }
}

/// Run the village through one scenario's lengths.
pub fn run(houses: &[SimHouse], lengths: (f64, f64, f64), seed: &str) -> Outcome {
    let mut rng = Rng::seeded(seed);
    let n = houses.len();
    let mut alone_ok = vec![0usize; n];
    let mut together_ok = vec![0usize; n];
    let mut gives = vec![0usize; n];
    let mut first_days: Vec<Vec<f64>> = vec![vec![]; n];
    let mut first_life: Vec<BTreeMap<String, usize>> = vec![BTreeMap::new(); n];
    for _ in 0..RUNS {
        let len = rng.tri(lengths.0, lengths.1, lengths.2);
        // Real days per household per lifeline in this run.
        let real: Vec<BTreeMap<&str, f64>> = houses
            .iter()
            .map(|h| h.days.iter().map(|(l, d)| (l.as_str(), d * rng.tri(USE_LOW, USE_MODE, USE_HIGH))).collect())
            .collect();
        for (i, r) in real.iter().enumerate() {
            let first = r.iter().min_by(|a, b| a.1.total_cmp(b.1));
            match first {
                Some((l, d)) if *d < len => {
                    first_days[i].push(*d);
                    *first_life[i].entry(l.to_string()).or_default() += 1;
                }
                _ => {
                    alone_ok[i] += 1;
                    first_days[i].push(f64::INFINITY);
                }
            }
        }
        // Together: own need first, then leftovers shared in proportion to need, lifeline by lifeline.
        let mut after = real.clone();
        for l in POOLED {
            let mut pool = 0.0;
            let mut short: Vec<(usize, f64)> = vec![];
            for (i, h) in houses.iter().enumerate() {
                if let Some(d) = real[i].get(l) {
                    if *d > len {
                        pool += (d - len) * h.people;
                        gives[i] += 1;
                    } else {
                        short.push((i, (len - d) * h.people));
                    }
                }
            }
            let need: f64 = short.iter().map(|s| s.1).sum();
            if need <= 0.0 || pool <= 0.0 {
                continue;
            }
            let share = (pool / need).min(1.0);
            for (i, gap) in short {
                if let Some(d) = after[i].get_mut(l) {
                    *d += gap * share / houses[i].people;
                }
            }
        }
        for (i, r) in after.iter().enumerate() {
            if r.values().all(|d| *d >= len - 1e-9) {
                together_ok[i] += 1;
            }
        }
    }
    let f = |k: usize| k as f64 / RUNS as f64;
    let houses_out: Vec<HouseOutcome> = houses
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let mut d = first_days[i].clone();
            d.sort_by(|a, b| a.total_cmp(b));
            let median = d.get(d.len() / 2).copied().filter(|x| x.is_finite());
            HouseOutcome {
                name: h.name.clone(),
                alone: f(alone_ok[i]),
                together: f(together_ok[i]),
                median_first_day: median.map(|m| (m * 10.0).round() / 10.0),
                first_lifeline: first_life[i].iter().max_by_key(|(_, c)| **c).map(|(l, _)| l.clone()),
                gives: gives[i] as f64 / (RUNS * POOLED.len()) as f64,
            }
        })
        .collect();
    Outcome {
        runs: RUNS,
        lasting_alone: houses_out.iter().map(|h| h.alone).sum(),
        lasting_together: houses_out.iter().map(|h| h.together).sum(),
        houses: houses_out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn house(name: &str, people: f64, fws: f64, energy: f64) -> SimHouse {
        SimHouse { name: name.into(), people, days: [("food_water_shelter".to_string(), fws), ("energy".to_string(), energy)].into() }
    }

    #[test]
    fn the_same_day_gives_the_same_figures() {
        let v = [house("A", 4.0, 30.0, 30.0), house("B", 2.0, 5.0, 30.0)];
        assert_eq!(run(&v, (7.0, 14.0, 28.0), "2026-11-27"), run(&v, (7.0, 14.0, 28.0), "2026-11-27"));
    }

    #[test]
    fn a_neighbors_leftovers_carry_a_short_household_through() {
        // A has far more than it needs; B runs short of food and water partway.
        let v = [house("A", 2.0, 120.0, 120.0), house("B", 4.0, 8.0, 60.0)];
        let o = run(&v, (10.0, 14.0, 21.0), "seed");
        let (a, b) = (&o.houses[0], &o.houses[1]);
        assert!(a.alone > 0.99 && a.together > 0.99, "sharing never costs the giver its own need");
        assert!(b.alone < 0.05, "alone, B rarely lasts: {}", b.alone);
        assert!(b.together > 0.95, "together, B is carried through: {}", b.together);
        assert_eq!(b.first_lifeline.as_deref(), Some("food_water_shelter"));
        assert!(o.lasting_together > o.lasting_alone);
    }

    #[test]
    fn medicine_and_other_lifelines_are_not_handed_over() {
        let mut b = house("B", 2.0, 60.0, 60.0);
        b.days.insert("health".into(), 3.0);
        let v = [house("A", 2.0, 200.0, 200.0), b];
        let o = run(&v, (10.0, 14.0, 21.0), "seed");
        assert!(o.houses[1].together < 0.01, "prescriptions are personal: no pooling of Health and Medical");
        assert_eq!(o.houses[1].first_lifeline.as_deref(), Some("health"));
    }

    #[test]
    fn triangular_draws_stay_in_range_and_center_on_the_mode() {
        let mut r = Rng::seeded("x");
        let xs: Vec<f64> = (0..10000).map(|_| r.tri(0.7, 1.0, 1.15)).collect();
        assert!(xs.iter().all(|x| (0.7..=1.15).contains(x)));
        let mean = xs.iter().sum::<f64>() / xs.len() as f64;
        assert!((mean - (0.7 + 1.0 + 1.15) / 3.0).abs() < 0.01, "{mean}");
    }
}
