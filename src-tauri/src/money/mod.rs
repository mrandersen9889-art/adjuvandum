//! Money in the household's own currency (author, 2026-11-30 and 2026-12-01).
//!
//! ```text
//!  Settings › Currency ──► household_setting 'currency' (ISO 4217 code; US dollars until chosen)
//!  every cost box ───────► cents (minor units) + a currency column, NULL meaning the household's
//!  reports and screens ──► fmt(): "$12.50" in the household's currency, "CAD 12.50" in any other
//!  totals ───────────────► never add two currencies: Totals keeps one sum per currency
//! ```
//!
//! The list is at least as wide as the postal codes the app knows (North America, Central America and
//! the Caribbean, Bermuda, Greenland, Saint Pierre and Miquelon), with the rest of the Caribbean and
//! Central America beside them. Money is optional everywhere: no cost box is ever required.

use crate::inventory::InvError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Currency {
    pub code: &'static str,
    pub name: &'static str,
    pub symbol: &'static str,
    /// Digits after the decimal point (all of these use two).
    pub digits: u8,
    /// Where it is used, in words.
    pub used_in: &'static str,
}

const fn c(code: &'static str, name: &'static str, symbol: &'static str, used_in: &'static str) -> Currency {
    Currency { code, name, symbol, digits: 2, used_in }
}

/// ISO 4217 currencies, in the order a household in North America is likeliest to want them.
pub const CURRENCIES: &[Currency] = &[
    c("USD", "US dollar", "$", "United States, Puerto Rico, the U.S. Virgin Islands, Turks and Caicos, the British Virgin Islands, Panama, El Salvador, Ecuador"),
    c("CAD", "Canadian dollar", "$", "Canada"),
    c("MXN", "Mexican peso", "$", "Mexico"),
    c("GTQ", "Guatemalan quetzal", "Q", "Guatemala"),
    c("BZD", "Belize dollar", "$", "Belize"),
    c("HNL", "Honduran lempira", "L", "Honduras"),
    c("NIO", "Nicaraguan córdoba", "C$", "Nicaragua"),
    c("CRC", "Costa Rican colón", "₡", "Costa Rica"),
    c("PAB", "Panamanian balboa", "B/.", "Panama (beside the US dollar)"),
    c("CUP", "Cuban peso", "$", "Cuba"),
    c("DOP", "Dominican peso", "$", "Dominican Republic"),
    c("HTG", "Haitian gourde", "G", "Haiti"),
    c("JMD", "Jamaican dollar", "$", "Jamaica"),
    c("BSD", "Bahamian dollar", "$", "The Bahamas"),
    c("BBD", "Barbadian dollar", "$", "Barbados"),
    c("TTD", "Trinidad and Tobago dollar", "$", "Trinidad and Tobago"),
    c("KYD", "Cayman Islands dollar", "$", "Cayman Islands"),
    c("BMD", "Bermudian dollar", "$", "Bermuda"),
    c("XCD", "East Caribbean dollar", "$", "Anguilla, Antigua and Barbuda, Dominica, Grenada, Montserrat, Saint Kitts and Nevis, Saint Lucia, Saint Vincent and the Grenadines"),
    c("AWG", "Aruban florin", "ƒ", "Aruba"),
    c("XCG", "Caribbean guilder", "Cg", "Curaçao and Sint Maarten (replaced the Netherlands Antillean guilder in 2025)"),
    c("GYD", "Guyanese dollar", "$", "Guyana"),
    c("SRD", "Surinamese dollar", "$", "Suriname"),
    c("EUR", "Euro", "€", "Guadeloupe, Martinique, Saint Martin, Saint Barthélemy, Saint Pierre and Miquelon"),
    c("DKK", "Danish krone", "kr.", "Greenland"),
];

pub const DEFAULT: &str = "USD";

pub fn find(code: &str) -> Option<&'static Currency> {
    CURRENCIES.iter().find(|c| c.code.eq_ignore_ascii_case(code.trim()))
}

/// A currency code from a form: one of the list, in capitals; None for blank (the household's).
pub fn check(code: Option<&str>) -> Result<Option<String>, InvError> {
    match code.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(c) => find(c).map(|c| Some(c.code.to_string())).ok_or_else(|| InvError::Invalid(format!("Unknown currency \"{c}\". Choose one from the list."))),
    }
}

/// The household's currency (Settings › Currency), US dollars until chosen.
pub fn household(conn: &Connection) -> Result<String, InvError> {
    Ok(conn
        .query_row("SELECT value FROM household_setting WHERE key = 'currency'", [], |r| r.get::<_, String>(0))
        .optional()?
        .and_then(|v| find(&v).map(|c| c.code.to_string()))
        .unwrap_or_else(|| DEFAULT.into()))
}

pub fn set_household(conn: &Connection, code: &str) -> Result<(), InvError> {
    let c = find(code).ok_or_else(|| InvError::Invalid(format!("Unknown currency \"{code}\". Choose one from the list.")))?;
    // An empty currency means "the household's": stamp what was entered so far with the old
    // currency first, so changing the setting never changes what an old receipt says.
    let old = household(conn)?;
    if old != c.code {
        for (table, amount) in [("lot", "cost_cents"), ("shopping_trip", "receipt_total_cents"), ("task_run", "cost_cents"), ("gift", "amount_usd"), ("repair", "cost_cents")] {
            conn.execute(&format!("UPDATE {table} SET currency = ?1 WHERE currency IS NULL AND {amount} IS NOT NULL"), [&old])?;
        }
        conn.execute("UPDATE shopping_trip SET currency = ?1 WHERE currency IS NULL AND budget_cents IS NOT NULL", [&old])?;
    }
    conn.execute(
        "INSERT INTO household_setting (key, value, modified_at) VALUES ('currency', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, modified_at = excluded.modified_at",
        params![c.code, crate::db::now_iso()],
    )?;
    crate::db::log_change(conn, "household_setting", None, "saved", &format!("Currency: {} ({})", c.name, c.code))?;
    Ok(())
}

/// "1,234.50": whole units with commas, and the cents.
fn amount(cents: i64) -> String {
    let whole = (cents.abs() / 100).to_string();
    let mut s = String::new();
    for (i, ch) in whole.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            s.push(',');
        }
        s.push(ch);
    }
    let s: String = s.chars().rev().collect();
    format!("{}{s}.{:02}", if cents < 0 { "-" } else { "" }, cents.abs() % 100)
}

/// An amount in cents: the household's currency with its symbol ("$12.50"); any other with its
/// code first ("CAD 12.50"), so two dollars are never mistaken for each other.
pub fn fmt(cents: i64, code: Option<&str>, household: &str) -> String {
    let code = code.filter(|c| !c.is_empty()).unwrap_or(household);
    if code.eq_ignore_ascii_case(household) {
        let sym = find(code).map(|c| c.symbol).unwrap_or("");
        let a = amount(cents);
        match a.strip_prefix('-') {
            Some(pos) => format!("-{sym}{pos}"),
            None => format!("{sym}{a}"),
        }
    } else {
        format!("{} {}", code.to_uppercase(), amount(cents))
    }
}

/// Whole units (a goal's money, a gift of money) written the same way.
pub fn fmt_units(units: f64, code: Option<&str>, household: &str) -> String {
    fmt((units * 100.0).round() as i64, code, household)
}

/// "This entry is in the household's currency", for SQL: `currency` empty or the household's code.
pub fn is_home(currency: Option<&str>, household: &str) -> bool {
    currency.is_none_or(|c| c.is_empty() || c.eq_ignore_ascii_case(household))
}

/// Sums kept apart by currency: amounts in two currencies are never added together.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Totals(pub BTreeMap<String, i64>);

impl Totals {
    pub fn add(&mut self, cents: i64, code: Option<&str>, household: &str) {
        let code = code.filter(|c| !c.is_empty()).unwrap_or(household).to_uppercase();
        *self.0.entry(code).or_default() += cents;
    }
    /// What is in the household's currency.
    pub fn home(&self, household: &str) -> i64 {
        self.0.get(household).copied().unwrap_or(0)
    }
    /// The household's currency first, then the others: "$120.00 and CAD 40.00".
    pub fn words(&self, household: &str) -> String {
        let mut parts = vec![fmt(self.home(household), None, household)];
        for (code, cents) in self.0.iter().filter(|(c, v)| c.as_str() != household && **v != 0) {
            parts.push(fmt(*cents, Some(code), household));
        }
        parts.join(" and ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_read_in_the_households_currency_and_others_carry_their_code() {
        assert_eq!(fmt(1250, None, "USD"), "$12.50");
        assert_eq!(fmt(123456789, None, "USD"), "$1,234,567.89");
        assert_eq!(fmt(-505, None, "USD"), "-$5.05");
        assert_eq!(fmt(1250, Some("CAD"), "USD"), "CAD 12.50");
        assert_eq!(fmt(1250, Some("EUR"), "EUR"), "€12.50");
        assert_eq!(fmt(1250, None, "GTQ"), "Q12.50");
        assert_eq!(fmt_units(40.0, None, "MXN"), "$40.00");
        let mut t = Totals::default();
        t.add(10000, None, "USD");
        t.add(2000, Some("USD"), "USD");
        t.add(4000, Some("CAD"), "USD");
        assert_eq!(t.home("USD"), 12000);
        assert_eq!(t.words("USD"), "$120.00 and CAD 40.00");
    }

    /// At least as wide as the postal codes the app knows (author, 2026-11-30).
    #[test]
    fn every_place_in_the_postal_data_has_its_currency() {
        for code in ["USD", "CAD", "MXN", "GTQ", "BZD", "HNL", "NIO", "CRC", "PAB", "CUP", "DOP", "HTG", "JMD", "BSD", "BBD", "TTD", "KYD", "BMD", "XCD", "AWG", "XCG", "EUR", "DKK"] {
            assert!(find(code).is_some(), "{code}");
        }
        assert_eq!(check(Some(" cad ")).unwrap(), Some("CAD".into()));
        assert_eq!(check(Some("")).unwrap(), None);
        assert!(check(Some("XYZ")).is_err());
        let codes: std::collections::BTreeSet<&str> = CURRENCIES.iter().map(|c| c.code).collect();
        assert_eq!(codes.len(), CURRENCIES.len(), "no currency twice");
    }

    #[test]
    fn the_household_currency_is_us_dollars_until_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let c = crate::db::open(&dir.path().join("t.db"), &crate::crypto::DbKey::generate().unwrap()).unwrap();
        assert_eq!(household(&c).unwrap(), "USD");
        set_household(&c, "cad").unwrap();
        assert_eq!(household(&c).unwrap(), "CAD");
        assert!(set_household(&c, "ZZZ").is_err());
    }
}
