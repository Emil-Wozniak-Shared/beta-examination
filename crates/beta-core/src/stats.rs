//! Descriptive statistics with Excel semantics (STDEV = sample SD, n − 1).
//!
//! All functions accept arbitrary input and return `None` instead of NaN.

/// Arithmetic mean of finite values; `None` for an empty slice.
pub fn mean(values: &[f64]) -> Option<f64> {
    let v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    Some(v.iter().sum::<f64>() / v.len() as f64)
}

/// Sample standard deviation (Excel `STDEV`); needs ≥ 2 finite values.
pub fn sd(values: &[f64]) -> Option<f64> {
    let v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if v.len() < 2 {
        return None;
    }
    let m = v.iter().sum::<f64>() / v.len() as f64;
    let ss: f64 = v.iter().map(|x| (x - m).powi(2)).sum();
    finite((ss / (v.len() - 1) as f64).sqrt())
}

/// Coefficient of variation in % (`100·SD/mean`).
pub fn cv_pct(values: &[f64]) -> Option<f64> {
    let m = mean(values)?;
    let s = sd(values)?;
    div(100.0 * s, m)
}

/// Deviation of `value` from `mean` in % (`value·100/mean − 100`).
pub fn diff_pct(value: f64, mean: f64) -> Option<f64> {
    div(value * 100.0, mean).map(|x| x - 100.0)
}

/// Safe division: `None` on zero divisor or non-finite result.
pub fn div(a: f64, b: f64) -> Option<f64> {
    if b == 0.0 {
        return None;
    }
    finite(a / b)
}

pub fn finite(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excel_like() {
        // Mel8V09!F5, F7 (Total)
        let t = [1976.0, 1982.0];
        assert_eq!(mean(&t), Some(1979.0));
        assert!((cv_pct(&t).unwrap() - 0.214383056448675).abs() < 1e-12);
        // Mel8V09!F8
        assert!((diff_pct(1976.0, 1979.0).unwrap() - -0.15159171298636).abs() < 1e-12);
    }

    #[test]
    fn degenerate() {
        assert_eq!(mean(&[]), None);
        assert_eq!(sd(&[1.0]), None);
        assert_eq!(cv_pct(&[0.0, 0.0]), None);
        assert_eq!(div(1.0, 0.0), None);
        assert_eq!(mean(&[f64::NAN, 2.0]), Some(2.0));
    }
}
