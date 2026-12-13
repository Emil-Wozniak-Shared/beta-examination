//! Between-run QC trends: Levey–Jennings charts with Westgard rules.
//!
//! One value per run and metric, in chronological order. The target mean and SD come either
//! from the first `n` runs (the baseline) or are entered by the user. Each run then gets a
//! z-score and the Westgard rules it violates. Like the rest of the crate, nothing here
//! panics: missing values are skipped, and a missing SD leaves the z-scores empty.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::calc::Results;
use crate::diag::{IssueCode, Lang, Severity};
use crate::model::Role;
use crate::stats;

/// A quantity tracked from run to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Metric {
    Ed50,
    Ed20,
    Ed80,
    /// Slope `b` of the log-logit line.
    Slope,
    AbsR,
    B0OverT,
    NsbOverT,
    TotalCpm,
    B0Cpm,
    ReadoutError,
    /// Mean readout of the n-th block of consecutive control tubes (1-based).
    Control(u16),
}

impl Metric {
    /// Metrics every run has (control levels depend on the layout).
    pub const FIXED: [Metric; 10] = [
        Metric::Ed50,
        Metric::Ed20,
        Metric::Ed80,
        Metric::Slope,
        Metric::AbsR,
        Metric::B0OverT,
        Metric::NsbOverT,
        Metric::TotalCpm,
        Metric::B0Cpm,
        Metric::ReadoutError,
    ];

    /// Stable machine-readable code (history files, CLI).
    pub fn code(self) -> String {
        match self {
            Metric::Ed50 => "ed50".into(),
            Metric::Ed20 => "ed20".into(),
            Metric::Ed80 => "ed80".into(),
            Metric::Slope => "slope".into(),
            Metric::AbsR => "abs-r".into(),
            Metric::B0OverT => "b0-t".into(),
            Metric::NsbOverT => "nsb-t".into(),
            Metric::TotalCpm => "total-cpm".into(),
            Metric::B0Cpm => "b0-cpm".into(),
            Metric::ReadoutError => "readout-error".into(),
            Metric::Control(n) => format!("control-{n}"),
        }
    }

    pub fn parse(code: &str) -> Option<Metric> {
        let code = code.trim().to_ascii_lowercase();
        if let Some(n) = code.strip_prefix("control-") {
            return n.parse().ok().filter(|n| *n > 0).map(Metric::Control);
        }
        Metric::FIXED.into_iter().find(|m| m.code() == code)
    }

    pub fn name(self, lang: Lang) -> String {
        match self {
            Metric::Control(n) => format!("{} {n}", lang.tr("Control")),
            m => lang.tr(m.name_en()).to_string(),
        }
    }

    /// English text (the translation key); controls are numbered by [`Metric::name`].
    pub fn name_en(self) -> &'static str {
        match self {
            Metric::Ed50 => "ED50",
            Metric::Ed20 => "ED20",
            Metric::Ed80 => "ED80",
            Metric::Slope => "Slope b",
            Metric::AbsR => "|r| of regression",
            Metric::B0OverT => "B0/T % (net)",
            Metric::NsbOverT => "NSB/T %",
            Metric::TotalCpm => "Total, mean cpm",
            Metric::B0Cpm => "B0, mean cpm",
            Metric::ReadoutError => "Readout error %",
            Metric::Control(_) => "Control",
        }
    }
}

/// Every metric available for one run. Missing values are left out.
pub fn metrics(r: &Results) -> Vec<(Metric, f64)> {
    let ed = |pct: f64| {
        r.ed.iter()
            .find(|e| (e.pct - pct).abs() < 1e-9)
            .and_then(|e| e.dose.value)
    };
    let fit = r.fit.value.as_ref();
    let mut v = vec![
        (Metric::Ed50, ed(50.0)),
        (Metric::Ed20, ed(20.0)),
        (Metric::Ed80, ed(80.0)),
        (Metric::Slope, fit.map(|f| f.b)),
        (Metric::AbsR, fit.map(|f| f.r.abs())),
        (Metric::B0OverT, r.b0_over_t_pct),
        (Metric::NsbOverT, r.nsb_over_t_pct),
        (Metric::TotalCpm, r.total.mean.value),
        (Metric::B0Cpm, r.b0.mean.value),
        (Metric::ReadoutError, r.backfit.readout_error_pct),
    ];
    for (i, level) in control_levels(r).into_iter().enumerate() {
        v.push((Metric::Control((i + 1) as u16), stats::mean(&level)));
    }
    v.into_iter()
        .filter_map(|(m, x)| x.filter(|x| x.is_finite()).map(|x| (m, x)))
        .collect()
}

/// Readouts of control tubes, split into levels at every gap in tube numbering.
/// Excluded tubes and tubes without a readout are skipped (a level may then be empty).
fn control_levels(r: &Results) -> Vec<Vec<f64>> {
    let mut levels: Vec<Vec<f64>> = Vec::new();
    let mut last: Option<u32> = None;
    for t in r.tubes.iter().filter(|t| t.role == Role::Control) {
        if last.is_none_or(|l| t.index != l + 1) {
            levels.push(Vec::new());
        }
        last = Some(t.index);
        let excluded = t.issues.iter().any(|i| i.code == IssueCode::Excluded);
        if let (false, Some(v), Some(level)) = (excluded, t.corrected.value, levels.last_mut()) {
            level.push(v);
        }
    }
    levels
}

/// Where the target mean and SD come from.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Target {
    /// Mean and SD of the first `n` runs that have a value (`0` = all runs).
    Baseline(usize),
    /// Values set by the user, e.g. from the kit insert or an earlier period.
    Fixed { mean: f64, sd: f64 },
}

impl Default for Target {
    fn default() -> Self {
        Target::Baseline(0)
    }
}

/// Westgard control rules, checked within one metric across consecutive runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Rule {
    /// One value beyond ±2 SD (warning).
    W12s,
    /// One value beyond ±3 SD.
    W13s,
    /// Two consecutive values beyond 2 SD on the same side.
    W22s,
    /// Two consecutive values more than 4 SD apart (one above +2 SD, one below −2 SD).
    R4s,
    /// Four consecutive values beyond 1 SD on the same side.
    W41s,
    /// Ten consecutive values on the same side of the mean.
    W10x,
}

impl Rule {
    pub const ALL: [Rule; 6] = [
        Rule::W12s,
        Rule::W13s,
        Rule::W22s,
        Rule::R4s,
        Rule::W41s,
        Rule::W10x,
    ];

    /// Westgard notation, e.g. `2-2s` (2₂s). The same in every language.
    pub fn code(self) -> &'static str {
        match self {
            Rule::W12s => "1-2s",
            Rule::W13s => "1-3s",
            Rule::W22s => "2-2s",
            Rule::R4s => "R-4s",
            Rule::W41s => "4-1s",
            Rule::W10x => "10x",
        }
    }

    /// 1₂s is a warning; the others reject the run.
    pub fn severity(self) -> Severity {
        match self {
            Rule::W12s => Severity::Warning,
            _ => Severity::Error,
        }
    }

    pub fn description(self, lang: Lang) -> &'static str {
        lang.tr(self.description_en())
    }

    pub fn description_en(self) -> &'static str {
        match self {
            Rule::W12s => "One value beyond 2 SD (warning)",
            Rule::W13s => "One value beyond 3 SD",
            Rule::W22s => "Two consecutive values beyond 2 SD on the same side",
            Rule::R4s => "Two consecutive values more than 4 SD apart",
            Rule::W41s => "Four consecutive values beyond 1 SD on the same side",
            Rule::W10x => "Ten consecutive values on the same side of the mean",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct LjPoint {
    pub value: Option<f64>,
    /// `(value − mean) / sd`; `None` without a value or a usable SD.
    pub z: Option<f64>,
    /// Rules violated at this run (the run that completes the pattern).
    pub rules: Vec<Rule>,
}

impl LjPoint {
    pub fn severity(&self) -> Option<Severity> {
        self.rules.iter().map(|r| r.severity()).max()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct LeveyJennings {
    pub mean: Option<f64>,
    pub sd: Option<f64>,
    /// Number of runs the mean and SD were computed from (0 for a fixed target).
    pub baseline_n: usize,
    /// One point per run, in the order given.
    pub points: Vec<LjPoint>,
}

impl LeveyJennings {
    /// CV % of the target (`100·SD/mean`).
    pub fn cv_pct(&self) -> Option<f64> {
        stats::div(100.0 * self.sd?, self.mean?)
    }
}

/// Build a Levey–Jennings chart for one metric. `values` are in run order; `None` marks a
/// run without this value (it is shown as a gap and breaks no rule).
pub fn levey_jennings(values: &[Option<f64>], target: Target) -> LeveyJennings {
    let values: Vec<Option<f64>> = values.iter().map(|v| v.filter(|x| x.is_finite())).collect();
    let (mean, sd, baseline_n) = match target {
        Target::Fixed { mean, sd } => (
            stats::finite(mean),
            stats::finite(sd).filter(|s| *s > 0.0),
            0,
        ),
        Target::Baseline(n) => {
            let present: Vec<f64> = values.iter().flatten().copied().collect();
            let take = if n == 0 {
                present.len()
            } else {
                n.min(present.len())
            };
            let base = &present[..take];
            (
                stats::mean(base),
                stats::sd(base).filter(|s| *s > 0.0),
                take,
            )
        }
    };
    let z: Vec<Option<f64>> = values
        .iter()
        .map(|v| {
            let (v, m, s) = (v.as_ref()?, mean?, sd?);
            stats::finite((v - m) / s)
        })
        .collect();

    // Rules look at consecutive runs that have a value; gaps are skipped.
    let present: Vec<(usize, f64)> = z
        .iter()
        .enumerate()
        .filter_map(|(i, z)| z.map(|z| (i, z)))
        .collect();
    let mut points: Vec<LjPoint> = values
        .iter()
        .zip(&z)
        .map(|(v, z)| LjPoint {
            value: *v,
            z: *z,
            rules: vec![],
        })
        .collect();
    for (k, &(i, zi)) in present.iter().enumerate() {
        let window = |n: usize| (k + 1 >= n).then(|| &present[k + 1 - n..=k]);
        let all_side = |w: &[(usize, f64)], lim: f64| {
            w.iter().all(|p| p.1 > lim) || w.iter().all(|p| p.1 < -lim)
        };
        let rules = &mut points[i].rules;
        if zi.abs() > 3.0 {
            rules.push(Rule::W13s);
        } else if zi.abs() > 2.0 {
            rules.push(Rule::W12s);
        }
        if let Some(w) = window(2) {
            if all_side(w, 2.0) {
                rules.push(Rule::W22s);
            }
            let (a, b) = (w[0].1, w[1].1);
            if (a > 2.0 && b < -2.0) || (a < -2.0 && b > 2.0) {
                rules.push(Rule::R4s);
            }
        }
        if window(4).is_some_and(|w| all_side(w, 1.0)) {
            rules.push(Rule::W41s);
        }
        if window(10).is_some_and(|w| all_side(w, 0.0)) {
            rules.push(Rule::W10x);
        }
    }
    LeveyJennings {
        mean,
        sd,
        baseline_n,
        points,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lj(v: &[f64], target: Target) -> LeveyJennings {
        let v: Vec<Option<f64>> = v.iter().map(|x| Some(*x)).collect();
        levey_jennings(&v, target)
    }

    fn fixed() -> Target {
        Target::Fixed {
            mean: 10.0,
            sd: 1.0,
        }
    }

    #[test]
    fn baseline_uses_first_runs() {
        let c = lj(&[9.0, 11.0, 10.0, 50.0], Target::Baseline(3));
        assert_eq!(c.baseline_n, 3);
        assert!((c.mean.unwrap() - 10.0).abs() < 1e-12);
        assert!((c.sd.unwrap() - 1.0).abs() < 1e-12);
        assert_eq!(c.points[3].rules, vec![Rule::W13s]);
        assert!((c.points[3].z.unwrap() - 40.0).abs() < 1e-12);
    }

    #[test]
    fn single_rules() {
        assert_eq!(lj(&[12.5], fixed()).points[0].rules, vec![Rule::W12s]);
        assert_eq!(lj(&[6.5], fixed()).points[0].rules, vec![Rule::W13s]);
        assert!(lj(&[11.9], fixed()).points[0].rules.is_empty());
        let c = lj(&[12.5, 12.2], fixed());
        assert_eq!(c.points[1].rules, vec![Rule::W12s, Rule::W22s]);
        let c = lj(&[12.5, 7.5], fixed());
        assert_eq!(c.points[1].rules, vec![Rule::W12s, Rule::R4s]);
        let c = lj(&[11.5, 11.2, 11.1, 11.9], fixed());
        assert!(c.points[2].rules.is_empty());
        assert_eq!(c.points[3].rules, vec![Rule::W41s]);
        let mut v = vec![10.5; 9];
        v.push(9.5);
        v.push(10.1);
        let c = lj(&v, fixed());
        assert!(c.points.iter().all(|p| !p.rules.contains(&Rule::W10x)));
        let c = lj(&[10.1; 10], fixed());
        assert_eq!(c.points[9].rules, vec![Rule::W10x]);
        assert!(c.points[8].rules.is_empty());
    }

    #[test]
    fn gaps_are_skipped_not_broken() {
        let c = levey_jennings(&[Some(12.5), None, Some(12.4)], fixed());
        assert_eq!(c.points[1], LjPoint::default());
        assert_eq!(c.points[2].rules, vec![Rule::W12s, Rule::W22s]);
    }

    #[test]
    fn degenerate_input_never_panics() {
        for t in [
            Target::Baseline(0),
            Target::Baseline(5),
            Target::Fixed {
                mean: f64::NAN,
                sd: 0.0,
            },
        ] {
            for v in [
                vec![],
                vec![Some(1.0)],
                vec![Some(1.0), Some(1.0)],
                vec![None, Some(f64::INFINITY), Some(f64::NAN)],
                vec![Some(f64::MAX), Some(-f64::MAX)],
            ] {
                let c = levey_jennings(&v, t);
                assert_eq!(c.points.len(), v.len());
                assert!(c.points.iter().all(|p| p.z.is_none_or(f64::is_finite)));
            }
        }
        // Identical values: no SD, so no z-scores and no rules.
        let c = lj(&[3.0, 3.0, 3.0], Target::Baseline(0));
        assert_eq!(c.sd, None);
        assert!(c.points.iter().all(|p| p.z.is_none() && p.rules.is_empty()));
    }

    #[test]
    fn metric_codes_roundtrip() {
        for m in Metric::FIXED.into_iter().chain([Metric::Control(3)]) {
            assert_eq!(Metric::parse(&m.code()), Some(m));
        }
        assert_eq!(Metric::parse("control-0"), None);
        assert_eq!(Metric::parse("nope"), None);
    }
}
