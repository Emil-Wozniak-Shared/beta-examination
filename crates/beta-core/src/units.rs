//! Concentration units: mass/volume units convert exactly; molar units need a molar mass.

/// Units offered in the UI (standards and results).
pub const UNITS: [&str; 13] = [
    "ng/ml", "pg/ml", "µg/ml", "mg/ml", "ng/dl", "µg/dl", "mg/dl", "ng/l", "µg/l", "mg/l",
    "pmol/l", "nmol/l", "µmol/l",
];

enum Kind {
    /// grams per litre
    Mass(f64),
    /// moles per litre
    Molar(f64),
}

fn kind(unit: &str) -> Option<Kind> {
    let u = unit
        .trim()
        .replace("ug", "µg")
        .replace("umol", "µmol")
        .replace('L', "l");
    Some(match u.as_str() {
        "pg/ml" => Kind::Mass(1e-9),
        "ng/ml" => Kind::Mass(1e-6),
        "µg/ml" => Kind::Mass(1e-3),
        "mg/ml" => Kind::Mass(1.0),
        "ng/dl" => Kind::Mass(1e-8),
        "µg/dl" => Kind::Mass(1e-5),
        "mg/dl" => Kind::Mass(1e-2),
        "ng/l" => Kind::Mass(1e-9),
        "µg/l" => Kind::Mass(1e-6),
        "mg/l" => Kind::Mass(1e-3),
        "pmol/l" => Kind::Molar(1e-12),
        "nmol/l" => Kind::Molar(1e-9),
        "µmol/l" => Kind::Molar(1e-6),
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnitError {
    Unknown(String),
    /// Mass ↔ molar conversion without a (positive) molar mass.
    MolarMassRequired,
}

impl std::fmt::Display for UnitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UnitError::Unknown(u) => write!(f, "unknown unit '{u}'"),
            UnitError::MolarMassRequired => write!(f, "molar mass required"),
        }
    }
}

/// Multiplicative factor converting a value in `from` to `to`. Empty `to` = same unit.
pub fn factor(from: &str, to: &str, molar_mass: Option<f64>) -> Result<f64, UnitError> {
    if to.trim().is_empty() || from.trim() == to.trim() {
        return Ok(1.0);
    }
    let a = kind(from).ok_or_else(|| UnitError::Unknown(from.into()))?;
    let b = kind(to).ok_or_else(|| UnitError::Unknown(to.into()))?;
    let m = molar_mass.filter(|m| m.is_finite() && *m > 0.0);
    // Convert both to grams per litre.
    let to_gpl = |k: &Kind| -> Result<f64, UnitError> {
        match k {
            Kind::Mass(g) => Ok(*g),
            Kind::Molar(mol) => Ok(mol * m.ok_or(UnitError::MolarMassRequired)?),
        }
    };
    if let (Kind::Molar(x), Kind::Molar(y)) = (&a, &b) {
        return Ok(x / y);
    }
    Ok(to_gpl(&a)? / to_gpl(&b)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mass_units() {
        assert_eq!(factor("ng/ml", "", None), Ok(1.0));
        assert!((factor("ng/ml", "pg/ml", None).unwrap() - 1000.0).abs() < 1e-9);
        assert!((factor("ng/ml", "µg/l", None).unwrap() - 1.0).abs() < 1e-12);
        assert!((factor("ng/ml", "µg/dl", None).unwrap() - 0.1).abs() < 1e-12);
    }

    #[test]
    fn molar_units() {
        // Cortisol, M = 362.46 g/mol: 1 ng/ml = 2.7589 nmol/l.
        let f = factor("ng/ml", "nmol/l", Some(362.46)).unwrap();
        assert!((f - 2.758925).abs() < 1e-5, "{f}");
        assert_eq!(
            factor("ng/ml", "nmol/l", None),
            Err(UnitError::MolarMassRequired)
        );
        assert!((factor("nmol/l", "pmol/l", None).unwrap() - 1000.0).abs() < 1e-9);
        assert!(matches!(
            factor("ng/ml", "furlongs", None),
            Err(UnitError::Unknown(_))
        ));
    }
}
