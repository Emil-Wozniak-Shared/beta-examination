//! The whole evaluation pipeline: `Assay -> Results` (ARCHITECTURE §6).
//!
//! Pure and cheap: the UI calls [`run`] again after every edit.

use std::collections::BTreeMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::curve::{self, Fit};
use crate::diag::{Computed, Issue, IssueCode, Severity};
use crate::model::{Assay, OutlierRule, REFERENCE_OFFSET, Role, Settings, Tube};
use crate::qc::{self, QcCheck};
use crate::stats;

/// Statistics of a replicate group (summary block, SPREADSHEET_SPEC §5).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct GroupStats {
    pub role: Role,
    /// Dose for standard groups.
    pub dose: Option<f64>,
    /// All tubes of the group (including excluded ones).
    pub tubes: Vec<u32>,
    /// Mean cpm of the valid tubes.
    pub mean: Computed<f64>,
    /// Number of valid tubes.
    pub n: usize,
    pub sd: Option<f64>,
    pub cv_pct: Option<f64>,
    /// Diff% from the mean for every tube with cpm (excluded ones too, for information).
    pub diffs: Vec<(u32, Option<f64>)>,
    /// %B0 (row 3 of the summary block).
    pub pct_b0: Option<f64>,
    /// %T (row 4 of the summary block).
    pub pct_t: Option<f64>,
}

/// One standard tube on the calibration curve (SPREADSHEET_SPEC §3, §4.2).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct StandardPoint {
    pub tube: u32,
    pub dose: Option<f64>,
    pub cpm: Option<f64>,
    /// Standard level number (1…), like `Mel8V09!P`.
    pub level: usize,
    pub pct_b: Computed<f64>,
    pub log_dose: Option<f64>,
    pub logit: Computed<f64>,
    /// Point entered the regression.
    pub used: bool,
    /// Back-calculated dose ("Odczyt").
    pub backfit: Computed<f64>,
    /// `(backfit − dose)·100/dose`.
    pub delta_pct: Option<f64>,
    /// `backfit / dose`.
    pub ratio: Option<f64>,
}

/// Back-fit quality summary (`Mel8V09!Q45:R47`).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct BackfitSummary {
    /// CV% of back-calculated replicates per level.
    pub level_cv: Vec<(f64, Option<f64>)>,
    pub mean_cv: Option<f64>,
    pub sd_cv: Option<f64>,
    pub mean_ratio: Option<f64>,
    pub sd_ratio: Option<f64>,
    /// "Błąd odczytu" = `sd_ratio·100/mean_ratio`.
    pub readout_error_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct EdPoint {
    /// %B, e.g. 80 → "B80".
    pub pct: f64,
    pub dose: Computed<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OutOfRange {
    /// cpm ≥ B0: below the curve, reported as "< LoD".
    BelowCurve,
    /// cpm ≤ NSB: above the curve, reported as "> max".
    AboveCurve,
}

/// Per-tube result.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct TubeResult {
    pub index: u32,
    pub role: Role,
    pub cpm: Option<f64>,
    pub pct_b: Option<f64>,
    /// Concentration read from the curve (in the tube).
    pub readout: Computed<f64>,
    /// Readout × dilution (samples only).
    pub corrected: Computed<f64>,
    /// Every issue concerning this tube.
    pub issues: Vec<Issue>,
}

/// Result of a sample group.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SampleResult {
    /// Index into `Assay::samples`.
    pub group: usize,
    /// 1-based pair number.
    pub number: usize,
    pub tubes: Vec<u32>,
    /// Mean concentration (dilution-corrected).
    pub mean: Computed<f64>,
    pub cv_pct: Option<f64>,
    /// Result below / above the standard range (with or without a number).
    pub out_of_range: Option<OutOfRange>,
    /// The violated range limit in result units (dilution and unit conversion applied).
    pub limit: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Results {
    pub total: GroupStats,
    pub nsb: GroupStats,
    pub b0: GroupStats,
    pub blank: Option<GroupStats>,
    /// Standard groups by dose (ascending order of appearance).
    pub standards: Vec<GroupStats>,
    /// B0 − NSB.
    pub net: Computed<f64>,
    /// (B0 − NSB)·100/T (`Mel8V09!P3`).
    pub b0_over_t_pct: Option<f64>,
    /// NSB·100/T (`Mel8V09!P6`).
    pub nsb_over_t_pct: Option<f64>,
    pub points: Vec<StandardPoint>,
    pub fit: Computed<Fit>,
    pub backfit: BackfitSummary,
    pub ed: Vec<EdPoint>,
    pub tubes: Vec<TubeResult>,
    pub samples: Vec<SampleResult>,
    pub qc: Vec<QcCheck>,
    /// Run-level issues (missing groups, no curve, failed QC, …).
    pub issues: Vec<Issue>,
}

impl Results {
    pub fn tube(&self, index: u32) -> Option<&TubeResult> {
        self.tubes.iter().find(|t| t.index == index)
    }

    /// Highest severity among run-level issues.
    pub fn severity(&self) -> Option<Severity> {
        crate::diag::max_severity(&self.issues)
    }
}

fn valid_cpm(t: &Tube) -> Option<f64> {
    if t.is_excluded() {
        return None;
    }
    t.cpm.filter(|c| c.is_finite())
}

fn group_stats(role: Role, dose: Option<f64>, tubes: &[&Tube]) -> GroupStats {
    let values: Vec<f64> = tubes.iter().filter_map(|t| valid_cpm(t)).collect();
    let mean = match stats::mean(&values) {
        Some(m) => Computed::ok(m),
        None => Computed::fail(Issue::new(
            IssueCode::EmptyGroup,
            match dose {
                Some(d) => format!("{} {d}", role.short()),
                None => role.short().to_string(),
            },
        )),
    };
    let diffs = tubes
        .iter()
        .filter_map(|t| {
            let c = t.cpm.filter(|c| c.is_finite())?;
            Some((t.index, mean.value.and_then(|m| stats::diff_pct(c, m))))
        })
        .collect();
    GroupStats {
        role,
        dose,
        tubes: tubes.iter().map(|t| t.index).collect(),
        n: values.len(),
        sd: stats::sd(&values),
        cv_pct: stats::cv_pct(&values),
        mean,
        diffs,
        pct_b0: None,
        pct_t: None,
    }
}

struct IssueMap(BTreeMap<u32, Vec<Issue>>);

impl IssueMap {
    fn add(&mut self, tube: u32, issue: Issue) {
        let v = self.0.entry(tube).or_default();
        if !v.contains(&issue) {
            v.push(issue);
        }
    }
    fn add_all(&mut self, tube: u32, issues: &[Issue]) {
        for i in issues {
            self.add(tube, i.clone());
        }
    }
}

/// Dixon's Q critical values at 95 % for n = 3..=10.
const DIXON_Q95: [f64; 8] = [0.970, 0.829, 0.710, 0.625, 0.568, 0.526, 0.493, 0.466];

/// Suggest replicate outliers according to the configured rule (never excludes).
fn flag_outliers(g: &GroupStats, members: &[&Tube], settings: &Settings, map: &mut IssueMap) {
    match settings.outlier_rule {
        OutlierRule::Off => {}
        OutlierRule::DiffPct => {
            if g.n < 2 {
                return;
            }
            for (tube, d) in &g.diffs {
                if let Some(d) = d
                    && d.abs() > settings.max_replicate_diff_pct
                {
                    map.add(
                        *tube,
                        Issue::new(IssueCode::ReplicateOutlier, format!("Diff% = {d:+.1}")),
                    );
                }
            }
        }
        OutlierRule::DixonQ => {
            let mut v: Vec<(f64, u32)> = members
                .iter()
                .filter_map(|t| valid_cpm(t).map(|c| (c, t.index)))
                .collect();
            let n = v.len();
            if !(3..=10).contains(&n) {
                return;
            }
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let range = v[n - 1].0 - v[0].0;
            if range <= 0.0 {
                return;
            }
            let crit = DIXON_Q95[n - 3];
            let q_low = (v[1].0 - v[0].0) / range;
            let q_high = (v[n - 1].0 - v[n - 2].0) / range;
            for (q, (_, tube)) in [(q_low, v[0]), (q_high, v[n - 1])] {
                if q > crit {
                    map.add(
                        tube,
                        Issue::new(
                            IssueCode::ReplicateOutlier,
                            format!("Dixon Q = {q:.3} > {crit}"),
                        ),
                    );
                }
            }
        }
    }
}

/// Evaluate an assay. Never panics; see [`crate::diag`].
pub fn run(assay: &Assay) -> Results {
    let s = &assay.settings;
    let mut res = Results::default();
    let mut map = IssueMap(BTreeMap::new());

    // Calibration tubes come from a reference curve when one is attached.
    let is_calib = |r: Role| matches!(r, Role::Total | Role::Nsb | Role::B0 | Role::Standard);
    let ref_tubes: Vec<Tube> = assay
        .reference
        .iter()
        .flat_map(|r| r.tubes.iter())
        .filter(|t| is_calib(t.role))
        .map(|t| Tube {
            index: t.index.saturating_add(REFERENCE_OFFSET),
            ..t.clone()
        })
        .collect();
    let use_reference = assay.reference.is_some();
    if let Some(r) = &assay.reference {
        res.issues.push(Issue::new(
            IssueCode::ReferenceCurve,
            format!("{} ({})", r.run_id, r.source_name),
        ));
    }
    let all_tubes: Vec<&Tube> = assay.tubes.iter().chain(ref_tubes.iter()).collect();

    for t in &all_tubes {
        if t.is_excluded() {
            let reason = t.excluded.clone().unwrap_or_default();
            map.add(t.index, Issue::new(IssueCode::Excluded, reason));
        }
        if t.cpm.is_none() && !matches!(t.role, Role::Unused | Role::Empty) {
            map.add(
                t.index,
                Issue::new(IssueCode::MissingCpm, format!("#{}", t.index)),
            );
        }
    }

    let by_role = |r: Role| -> Vec<&Tube> {
        let src: &mut dyn Iterator<Item = &Tube> = if use_reference && is_calib(r) {
            &mut ref_tubes.iter()
        } else {
            &mut assay.tubes.iter()
        };
        src.filter(|t| t.role == r).collect()
    };
    if use_reference {
        for t in assay.tubes.iter().filter(|t| is_calib(t.role)) {
            map.add(t.index, Issue::new(IssueCode::ReferenceCurve, "ignored"));
        }
    }

    // --- control groups -------------------------------------------------------------------
    res.total = group_stats(Role::Total, None, &by_role(Role::Total));
    res.nsb = group_stats(Role::Nsb, None, &by_role(Role::Nsb));
    res.b0 = group_stats(Role::B0, None, &by_role(Role::B0));
    let blanks = by_role(Role::Blank);
    if !blanks.is_empty() {
        res.blank = Some(group_stats(Role::Blank, None, &blanks));
    }

    // Missing T only limits %T/QC; missing NSB or B0 prevents the curve.
    for (g, sev, role) in [
        (&res.total, Severity::Warning, Role::Total),
        (&res.nsb, Severity::Error, Role::Nsb),
        (&res.b0, Severity::Error, Role::B0),
    ] {
        for i in &g.mean.issues {
            res.issues.push(i.clone().with_severity(sev));
        }
        flag_outliers(g, &by_role(role), s, &mut map);
        if let Some(cv) = g.cv_pct
            && cv > s.max_cv_pct
        {
            for t in &g.tubes {
                map.add(
                    *t,
                    Issue::new(
                        IssueCode::HighCv,
                        format!("{} c.v. = {cv:.1} %", g.role.short()),
                    ),
                );
            }
        }
    }

    let t_mean = res.total.mean.value;
    let nsb_mean = res.nsb.mean.value;
    res.net = match (res.b0.mean.value, nsb_mean) {
        (Some(b0), Some(nsb)) => {
            let net = b0 - nsb;
            if net > 0.0 {
                Computed::ok(net)
            } else {
                let i = Issue::new(IssueCode::NonPositiveNet, format!("{net:.3}"));
                res.issues.push(i.clone());
                Computed::fail(i)
            }
        }
        _ => Computed::fail(Issue::new(IssueCode::NoCurve, "NSB/B0")),
    };
    let net = res.net.value;

    // Summary block rows 3–4 (SPREADSHEET_SPEC §5).
    let pct_t = |x: Option<f64>| -> Option<f64> { stats::div(x? * 100.0, t_mean?) };
    let pct_net = |x: Option<f64>| -> Option<f64> { stats::div(x? * 100.0, net?) };
    let minus_nsb = |m: Option<f64>| -> Option<f64> { Some(m? - nsb_mean?) };
    res.total.pct_t = pct_t(t_mean);
    res.nsb.pct_b0 = pct_net(nsb_mean);
    res.nsb.pct_t = pct_t(nsb_mean);
    res.b0.pct_b0 = pct_net(minus_nsb(res.b0.mean.value));
    res.b0.pct_t = pct_t(minus_nsb(res.b0.mean.value));
    res.b0_over_t_pct = pct_t(net);
    res.nsb_over_t_pct = pct_t(nsb_mean);

    if let (Some(bl), Some(nsb)) = (&res.blank, nsb_mean)
        && let Some(bm) = bl.mean.value
        && let Some(d) = stats::diff_pct(bm, nsb)
        && d.abs() > s.max_blank_vs_nsb_pct
    {
        res.issues.push(Issue::new(
            IssueCode::BlankDiffersFromNsb,
            format!("{bm:.1} vs {nsb:.1} cpm ({d:+.0} %)"),
        ));
    }

    // --- standards ------------------------------------------------------------------------
    let std_tubes = by_role(Role::Standard);
    let mut levels: Vec<f64> = Vec::new();
    for t in &std_tubes {
        if let Some(d) = t.dose.filter(|d| d.is_finite() && *d > 0.0)
            && !levels.iter().any(|l| (l - d).abs() <= 1e-12 * d.abs())
        {
            levels.push(d);
        }
    }
    let level_of = |d: f64| levels.iter().position(|l| (l - d).abs() <= 1e-12 * d.abs());

    for d in &levels {
        let members: Vec<&Tube> = std_tubes
            .iter()
            .copied()
            .filter(|t| t.dose.and_then(level_of) == level_of(*d))
            .collect();
        let mut g = group_stats(Role::Standard, Some(*d), &members);
        g.pct_b0 = pct_net(minus_nsb(g.mean.value));
        g.pct_t = pct_t(minus_nsb(g.mean.value));
        flag_outliers(&g, &members, s, &mut map);
        res.standards.push(g);
    }

    for t in &std_tubes {
        let mut p = StandardPoint {
            tube: t.index,
            dose: t.dose,
            cpm: t.cpm,
            level: t.dose.and_then(level_of).map(|l| l + 1).unwrap_or(0),
            ..Default::default()
        };
        let dose_ok = t.dose.filter(|d| d.is_finite() && *d > 0.0);
        if dose_ok.is_none() {
            map.add(
                t.index,
                Issue::new(IssueCode::InvalidDose, format!("#{}", t.index)),
            );
        }
        p.log_dose = dose_ok.map(f64::log10);
        if let (Some(cpm), Some(nsb), Some(n)) = (t.cpm, nsb_mean, net) {
            p.pct_b = curve::pct_b(cpm, nsb, n);
            p.logit = p.pct_b.clone().and_then(curve::logit);
        } else {
            p.pct_b = Computed::fail(Issue::new(IssueCode::NotComputable, "%B"));
            p.logit = p.pct_b.clone();
        }
        p.used = !t.is_excluded() && p.log_dose.is_some() && p.logit.value.is_some();
        if !p.used && !t.is_excluded() {
            let mut detail = format!("#{}", t.index);
            if let Some(i) = p.logit.issues.first() {
                detail = format!("#{} ({:?})", t.index, i.code);
            }
            map.add(t.index, Issue::new(IssueCode::StandardDropped, detail));
            map.add_all(t.index, &p.logit.issues);
        }
        res.points.push(p);
    }

    res.fit = if let (Some(nsb), Some(n)) = (nsb_mean, net) {
        let cal = |cpm: f64, dose: f64| {
            curve::pct_b(cpm, nsb, n)
                .value
                .map(|pct| curve::CalPoint { dose, cpm, pct })
        };
        let std_cal: Vec<curve::CalPoint> = res
            .points
            .iter()
            .filter(|p| p.used)
            .filter_map(|p| cal(p.cpm?, p.dose?))
            .collect();
        let b0_cal: Vec<curve::CalPoint> = by_role(Role::B0)
            .iter()
            .filter(|t| !t.is_excluded())
            .filter_map(|t| cal(t.cpm?, 0.0))
            .collect();
        let mut f = curve::fit_model(s.curve_model, &std_cal, &b0_cal);
        if s.curve_model != curve::CurveModel::LogLogit {
            let i = Issue::new(IssueCode::AlternativeModel, s.curve_model.code());
            res.issues.push(i.clone());
            f.push(i);
        }
        // Exact dose range from the entered doses (avoids 10^log10 rounding).
        let doses: Vec<f64> = res
            .points
            .iter()
            .filter(|p| p.used)
            .filter_map(|p| p.dose)
            .collect();
        if let Some(fv) = f.value.as_mut()
            && !doses.is_empty()
        {
            fv.dose_min = doses.iter().copied().fold(f64::INFINITY, f64::min);
            fv.dose_max = doses.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        }
        f
    } else {
        Computed::fail(Issue::new(IssueCode::NoCurve, "NSB/B0"))
    };
    if res.fit.value.is_none() {
        for i in &res.fit.issues {
            if !res.issues.contains(i) {
                res.issues.push(i.clone());
            }
        }
    }

    // Back-fit of the standards.
    if let (Some(fit), Some(nsb), Some(n)) = (res.fit.value, nsb_mean, net) {
        for p in &mut res.points {
            if let Some(cpm) = p.cpm {
                p.backfit = fit.readout(cpm, nsb, n);
                // Extrapolation is meaningless for the standards themselves.
                p.backfit
                    .issues
                    .retain(|i| i.code != IssueCode::Extrapolated);
                if let (Some(b), Some(d)) = (p.backfit.value, p.dose) {
                    p.delta_pct = stats::div((b - d) * 100.0, d);
                    p.ratio = stats::div(b, d);
                }
            }
        }
        for (li, d) in levels.iter().enumerate() {
            let vals: Vec<f64> = res
                .points
                .iter()
                .filter(|p| p.used && p.level == li + 1)
                .filter_map(|p| p.backfit.value)
                .collect();
            res.backfit.level_cv.push((*d, stats::cv_pct(&vals)));
        }
        let cvs: Vec<f64> = res
            .backfit
            .level_cv
            .iter()
            .filter_map(|(_, c)| *c)
            .collect();
        res.backfit.mean_cv = stats::mean(&cvs);
        res.backfit.sd_cv = stats::sd(&cvs);
        let ratios: Vec<f64> = res
            .points
            .iter()
            .filter(|p| p.used)
            .filter_map(|p| p.ratio)
            .collect();
        res.backfit.mean_ratio = stats::mean(&ratios);
        res.backfit.sd_ratio = stats::sd(&ratios);
        res.backfit.readout_error_pct = res
            .backfit
            .sd_ratio
            .zip(res.backfit.mean_ratio)
            .and_then(|(sd, m)| stats::div(sd * 100.0, m));
        res.ed = [80.0, 50.0, 20.0]
            .into_iter()
            .map(|pct| EdPoint {
                pct,
                dose: fit.dose_at_pct(pct),
            })
            .collect();
    } else {
        res.ed = [80.0, 50.0, 20.0]
            .into_iter()
            .map(|pct| EdPoint {
                pct,
                dose: Computed::fail(Issue::new(IssueCode::NoCurve, "")),
            })
            .collect();
    }

    // --- tubes & samples ------------------------------------------------------------------
    let mut dilution_of: BTreeMap<u32, f64> = BTreeMap::new();
    for g in &assay.samples {
        for t in &g.tubes {
            dilution_of.insert(*t, g.dilution);
        }
    }
    let m = &assay.meta;
    let unit_factor: Computed<f64> =
        match crate::units::factor(&m.unit, &m.result_unit, m.molar_mass) {
            Ok(f) => Computed::ok(f),
            Err(e) => {
                let i = Issue::new(
                    IssueCode::InvalidUnit,
                    format!("{} → {}: {e}", m.unit, m.result_unit),
                );
                res.issues.push(i.clone());
                Computed::fail(i)
            }
        };

    for t in &all_tubes {
        let mut tr = TubeResult {
            index: t.index,
            role: t.role,
            cpm: t.cpm,
            ..Default::default()
        };
        if let (Some(cpm), Some(nsb), Some(n)) = (t.cpm, nsb_mean, net) {
            tr.pct_b = curve::pct_b(cpm, nsb, n).value;
        }
        let readable = matches!(t.role, Role::Sample | Role::Control | Role::Standard);
        if readable {
            tr.readout = match (t.cpm, nsb_mean, net, res.fit.value) {
                (None, ..) => Computed::fail(Issue::new(IssueCode::MissingCpm, "")),
                (Some(cpm), Some(nsb), Some(n), Some(fit)) => fit.readout(cpm, nsb, n),
                _ => Computed::fail(Issue::new(IssueCode::NoCurve, "")),
            };
            let dil = if t.role == Role::Sample {
                dilution_of.get(&t.index).copied().unwrap_or(1.0)
            } else {
                1.0
            };
            tr.corrected = tr.readout.clone().and_then(|v| {
                if dil.is_finite() && dil > 0.0 {
                    Computed::ok(v * dil)
                } else {
                    Computed::fail(Issue::new(IssueCode::InvalidDilution, format!("{dil}")))
                }
            });
            if t.role == Role::Sample {
                let f = unit_factor.clone();
                tr.corrected = tr.corrected.and_then(|v| f.map(|f| v * f));
            }
            if t.role != Role::Standard
                && let (Some(cpm), Some(limit)) = (t.cpm, s.empty_limit(nsb_mean))
                && cpm < limit
            {
                tr.corrected.push(Issue::new(
                    IssueCode::PossiblyEmpty,
                    format!("{cpm} cpm < {}", curve::fmt_g(limit)),
                ));
            }
            if t.role != Role::Standard {
                map.add_all(t.index, &tr.corrected.issues);
            }
        }
        res.tubes.push(tr);
    }

    for (gi, g) in assay.samples.iter().enumerate() {
        let mut sr = SampleResult {
            group: gi,
            number: gi + 1,
            tubes: g.tubes.clone(),
            ..Default::default()
        };
        let mut values = Vec::new();
        let mut invalid = 0usize;
        let mut above_b0 = 0usize;
        let mut below_nsb = 0usize;
        let mut considered = 0usize;
        for ti in &g.tubes {
            let excluded = assay.tube(*ti).is_none_or(|t| t.is_excluded());
            let Some(tr) = res.tube(*ti) else { continue };
            for i in &tr.corrected.issues {
                let detail = if i.detail.is_empty() {
                    format!("#{ti}")
                } else {
                    format!("#{ti} {}", i.detail)
                };
                sr.mean.push(Issue {
                    detail,
                    ..i.clone()
                });
            }
            if excluded {
                sr.mean
                    .push(Issue::new(IssueCode::Excluded, format!("#{ti}")));
                continue;
            }
            considered += 1;
            match tr.corrected.value {
                Some(v) => values.push(v),
                None => {
                    invalid += 1;
                    if tr.corrected.has(IssueCode::AboveB0) {
                        above_b0 += 1;
                    }
                    if tr.corrected.has(IssueCode::BelowNsb) {
                        below_nsb += 1;
                    }
                }
            }
        }
        if invalid > 0 && !values.is_empty() {
            if s.use_partial_groups {
                sr.mean.push(Issue::new(
                    IssueCode::PartialGroup,
                    format!("{}/{}", values.len(), considered),
                ));
            } else {
                values.clear();
            }
        }
        sr.mean.value = stats::mean(&values);
        if sr.mean.value.is_some() {
            // A result exists: failures of individual tubes are warnings for the group.
            for i in &mut sr.mean.issues {
                if i.severity == Severity::Error {
                    i.severity = Severity::Warning;
                }
            }
        }
        // Range markers: the standard range expressed in this sample's result units.
        let scale = unit_factor.value.map(|f| f * g.dilution);
        let range = res
            .fit
            .value
            .zip(scale)
            .map(|(f, k)| (f.dose_min * k, f.dose_max * k));
        if let (Some(v), Some((lo, hi))) = (sr.mean.value, range) {
            if v < lo * (1.0 - 1e-9) {
                sr.out_of_range = Some(OutOfRange::BelowCurve);
                sr.limit = Some(lo);
            } else if v > hi * (1.0 + 1e-9) {
                sr.out_of_range = Some(OutOfRange::AboveCurve);
                sr.limit = Some(hi);
            }
        }
        if sr.mean.value.is_none() {
            if considered > 0 && above_b0 == considered {
                sr.out_of_range = Some(OutOfRange::BelowCurve);
                sr.limit = range.map(|r| r.0);
            } else if considered > 0 && below_nsb == considered {
                sr.out_of_range = Some(OutOfRange::AboveCurve);
                sr.limit = range.map(|r| r.1);
            }
            if considered == 0 {
                sr.mean
                    .push(Issue::new(IssueCode::EmptyGroup, format!("{}", gi + 1)));
            }
        }
        sr.cv_pct = stats::cv_pct(&values);
        if let Some(cv) = sr.cv_pct
            && cv > s.max_cv_pct
        {
            sr.mean
                .push(Issue::new(IssueCode::HighCv, format!("{cv:.1} %")));
        }
        res.samples.push(sr);
    }

    // --- QC ---------------------------------------------------------------------------------
    res.qc = qc::evaluate(&res, s);
    for c in &res.qc {
        if c.pass == Some(false) {
            res.issues
                .push(Issue::new(IssueCode::QcFail, c.item.name(crate::Lang::EN)));
        }
    }

    // Attach per-tube issues collected along the way.
    for tr in &mut res.tubes {
        if let Some(v) = map.0.remove(&tr.index) {
            for i in v {
                if !tr.issues.contains(&i) {
                    tr.issues.push(i);
                }
            }
        }
    }
    res
}
