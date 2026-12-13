//! Labels and number formatting shared by exports, the CLI and the GUI.

use beta_core::calc::{OutOfRange, SampleResult};
use beta_core::{Issue, Lang, Severity};

/// Translate a report label (English key; catalogues in `lang/`). Unknown keys are
/// returned unchanged.
pub fn t(lang: Lang, key: &'static str) -> &'static str {
    lang.tr(key)
}

/// `Some(v)` → fixed decimals, `None` → `—`.
pub fn num(v: Option<f64>, decimals: usize) -> String {
    match v {
        Some(v) if v.is_finite() => format!("{v:.decimals$}"),
        _ => "—".to_string(),
    }
}

/// Text shown for a sample result: a number; outside the standard range a marker with the
/// range limit and (when computable) the extrapolated number, e.g. `< 1.25 (0.422)`;
/// `< LoD` / `> max` when no curve limit is known; `—` when there is no result.
pub fn sample_value(s: &SampleResult, decimals: usize) -> String {
    let lim = |sign: &str, fallback: &str| match s.limit {
        Some(l) => format!("{sign} {}", beta_core::curve::fmt_g(round_sig(l))),
        None => fallback.to_string(),
    };
    match (s.mean.value, s.out_of_range) {
        (Some(v), Some(OutOfRange::BelowCurve)) => {
            format!("{} ({})", lim("<", "<"), num(Some(v), decimals))
        }
        (Some(v), Some(OutOfRange::AboveCurve)) => {
            format!("{} ({})", lim(">", ">"), num(Some(v), decimals))
        }
        (Some(v), None) => num(Some(v), decimals),
        (None, Some(OutOfRange::BelowCurve)) => lim("<", "< LoD"),
        (None, Some(OutOfRange::AboveCurve)) => lim(">", "> max"),
        (None, None) => "—".into(),
    }
}

/// Round to 6 significant digits (hides binary noise such as 79.99999999).
fn round_sig(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let mag = 10f64.powi(5 - v.abs().log10().floor() as i32);
    (v * mag).round() / mag
}

/// Unit of sample results (result unit, or the standards unit when not set).
pub fn result_unit(m: &beta_core::AssayMeta) -> String {
    let u = if m.result_unit.trim().is_empty() {
        m.unit.trim()
    } else {
        m.result_unit.trim()
    };
    if u.is_empty() {
        "ng/ml".into()
    } else {
        u.to_string()
    }
}

/// Unit of the standards.
pub fn std_unit(m: &beta_core::AssayMeta) -> String {
    if m.unit.trim().is_empty() {
        "ng/ml".into()
    } else {
        m.unit.trim().to_string()
    }
}

/// Join issue descriptions (most severe first).
pub fn issues_text(issues: &[Issue], lang: Lang) -> String {
    let mut v: Vec<&Issue> = issues.iter().collect();
    v.sort_by_key(|i| std::cmp::Reverse(i.severity));
    v.iter()
        .map(|i| i.describe(lang))
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn severity_name(s: Option<Severity>) -> &'static str {
    match s {
        Some(Severity::Error) => "error",
        Some(Severity::Warning) => "warning",
        Some(Severity::Info) => "info",
        None => "ok",
    }
}
