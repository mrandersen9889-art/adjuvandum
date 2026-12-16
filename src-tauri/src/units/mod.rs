//! Unit conversions: U.S. customary units for the household, metric inside.
//!
//! The formulas (NASEM 2023) need centimeters and kilograms, and the DRI
//! tables use milligrams and micrograms, which U.S. labels use too ("mcg" is
//! the same as µg). The household enters and sees feet, inches, pounds and
//! U.S. volumes; the app converts behind the scenes.
//!
//! Length, mass and volume factors are exact by definition (the 1959
//! international yard and pound). Vitamin factors are from the DRI conversion
//! table (Health Canada, "Dietary reference intakes tables: Overview").

// ---------------------------------------------------------------- body size

pub const CM_PER_INCH: f64 = 2.54;
pub const KG_PER_POUND: f64 = 0.453_592_37;

pub fn inches_to_cm(inches: f64) -> f64 {
    inches * CM_PER_INCH
}
pub fn feet_inches_to_cm(feet: f64, inches: f64) -> f64 {
    inches_to_cm(feet * 12.0 + inches)
}
pub fn cm_to_inches(cm: f64) -> f64 {
    cm / CM_PER_INCH
}
/// Whole feet and remaining inches, e.g. 165 cm -> (5, 4.96).
pub fn cm_to_feet_inches(cm: f64) -> (u32, f64) {
    let total = cm_to_inches(cm);
    let feet = (total / 12.0).floor();
    (feet as u32, total - feet * 12.0)
}
pub fn pounds_to_kg(lb: f64) -> f64 {
    lb * KG_PER_POUND
}
pub fn kg_to_pounds(kg: f64) -> f64 {
    kg / KG_PER_POUND
}

// -------------------------------------------------------------------- volume

/// U.S. liquid gallon = 231 cubic inches, exactly.
pub const LITERS_PER_US_GALLON: f64 = 3.785_411_784;
pub const ML_PER_US_FL_OZ: f64 = 29.573_529_562_5;

pub fn gallons_to_liters(gal: f64) -> f64 {
    gal * LITERS_PER_US_GALLON
}
pub fn liters_to_gallons(l: f64) -> f64 {
    l / LITERS_PER_US_GALLON
}
pub fn fl_oz_to_ml(oz: f64) -> f64 {
    oz * ML_PER_US_FL_OZ
}

// --------------------------------------------------------------- temperature

pub fn f_to_c(f: f64) -> f64 {
    (f - 32.0) * 5.0 / 9.0
}
pub fn c_to_f(c: f64) -> f64 {
    c * 9.0 / 5.0 + 32.0
}

// ------------------------------------------------------- vitamins and labels

/// Vitamin D: 1 µg = 40 IU.
pub const VITAMIN_D_IU_PER_UG: f64 = 40.0;
/// Vitamin A as preformed retinol: 1 IU = 0.3 µg retinol, so 1 µg RAE = 3.333… IU
/// (the DRI tables print 3.33, rounded). Beta-carotene IU convert differently
/// and are not covered here.
pub const VITAMIN_A_RETINOL_IU_PER_UG: f64 = 1.0 / 0.3;
/// Vitamin E: 1 mg alpha-tocopherol = 1.49 IU natural (d-) form, 2.22 IU synthetic (dl-) form.
pub const VITAMIN_E_IU_PER_MG_NATURAL: f64 = 1.49;
pub const VITAMIN_E_IU_PER_MG_SYNTHETIC: f64 = 2.22;
/// Folate: 1 µg DFE = 1 µg food folate = 0.6 µg folic acid with food = 0.5 µg folic acid on an empty stomach.
pub const DFE_PER_UG_FOLIC_ACID_WITH_FOOD: f64 = 1.0 / 0.6;
pub const DFE_PER_UG_FOLIC_ACID_EMPTY_STOMACH: f64 = 1.0 / 0.5;
/// Sodium to salt: grams of sodium × 2.53 = grams of salt.
pub const SALT_PER_SODIUM: f64 = 2.53;

pub fn vitamin_d_iu_to_ug(iu: f64) -> f64 {
    iu / VITAMIN_D_IU_PER_UG
}
pub fn vitamin_d_ug_to_iu(ug: f64) -> f64 {
    ug * VITAMIN_D_IU_PER_UG
}
pub fn vitamin_a_retinol_iu_to_ug(iu: f64) -> f64 {
    iu / VITAMIN_A_RETINOL_IU_PER_UG
}
pub fn vitamin_a_ug_to_retinol_iu(ug: f64) -> f64 {
    ug * VITAMIN_A_RETINOL_IU_PER_UG
}
pub fn vitamin_e_iu_to_mg(iu: f64, synthetic: bool) -> f64 {
    iu / if synthetic { VITAMIN_E_IU_PER_MG_SYNTHETIC } else { VITAMIN_E_IU_PER_MG_NATURAL }
}
pub fn folic_acid_to_dfe(ug: f64, with_food: bool) -> f64 {
    ug * if with_food { DFE_PER_UG_FOLIC_ACID_WITH_FOOD } else { DFE_PER_UG_FOLIC_ACID_EMPTY_STOMACH }
}
pub fn sodium_mg_to_salt_mg(mg: f64) -> f64 {
    mg * SALT_PER_SODIUM
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn body_size_round_trips() {
        assert!(close(feet_inches_to_cm(5.0, 5.0), 165.1, 1e-9));
        assert!(close(pounds_to_kg(140.0), 63.502_931_8, 1e-6));
        assert!(close(kg_to_pounds(pounds_to_kg(187.3)), 187.3, 1e-9));
        let (ft, inch) = cm_to_feet_inches(feet_inches_to_cm(6.0, 1.5));
        assert_eq!(ft, 6);
        assert!(close(inch, 1.5, 1e-9));
    }

    #[test]
    fn volumes_and_temperature() {
        assert!(close(gallons_to_liters(1.0), 3.785_411_784, 1e-12));
        assert!(close(fl_oz_to_ml(128.0), 3785.411_784, 1e-6)); // 128 fl oz = 1 gallon
        assert!(close(f_to_c(212.0), 100.0, 1e-12));
        assert!(close(c_to_f(-40.0), -40.0, 1e-12));
    }

    #[test]
    fn label_conversions() {
        assert!(close(vitamin_d_iu_to_ug(1000.0), 25.0, 1e-12)); // a common 1,000 IU vitamin D pill
        assert!(close(vitamin_e_iu_to_mg(400.0, true), 180.18, 0.01));
        assert!(close(folic_acid_to_dfe(400.0, true), 666.67, 0.01));
        assert!(close(sodium_mg_to_salt_mg(2300.0), 5819.0, 1e-9));
    }
}
