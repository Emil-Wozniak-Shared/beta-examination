//! Standard curve. The default is the workbook's log-logit line
//! `logit(%B) = a + b·log10(dose)` fitted by least squares (SPREADSHEET_SPEC §3–§4).
//! Alternative models (not in the workbook, SPREADSHEET_SPEC §9) can be chosen in
//! [`crate::Settings::curve_model`].

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::diag::{Computed, Issue, IssueCode};

/// Net binding in % of B0: `(cpm − NSB)·100 / (B0 − NSB)`.
pub fn pct_b(cpm: f64, nsb: f64, net: f64) -> Computed<f64> {
    if net.is_nan() || net <= 0.0 {
        return Computed::fail(Issue::new(IssueCode::NonPositiveNet, format!("{net:.3}")));
    }
    Computed::finite((cpm - nsb) * 100.0 / net, "%B")
}

/// `log10(p / (100 − p))`. Values outside (0, 100) cannot be transformed.
pub fn logit(pct: f64) -> Computed<f64> {
    if !pct.is_finite() {
        return Computed::fail(Issue::new(IssueCode::NotComputable, "%B"));
    }
    if pct >= 100.0 {
        return Computed::fail(Issue::new(IssueCode::AboveB0, format!("%B = {pct:.2}")));
    }
    if pct <= 0.0 {
        return Computed::fail(Issue::new(IssueCode::BelowNsb, format!("%B = {pct:.2}")));
    }
    Computed::finite((pct / (100.0 - pct)).log10(), "logit")
}

/// Curve model. [`CurveModel::LogLogit`] reproduces the workbook and is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum CurveModel {
    /// Log-logit line, ordinary least squares (the workbook).
    #[default]
    LogLogit,
    /// Log-logit line weighted by 1/var(logit) with Poisson counting error.
    LogLogitWeighted,
    /// Four-parameter logistic in %B (B0 tubes at dose 0), unweighted.
    FourPl,
    /// Four-parameter logistic, weights 1/cpm² (constant CV).
    FourPlWeighted,
}

impl CurveModel {
    pub const ALL: [CurveModel; 4] = [
        CurveModel::LogLogit,
        CurveModel::LogLogitWeighted,
        CurveModel::FourPl,
        CurveModel::FourPlWeighted,
    ];

    pub fn index(self) -> usize {
        CurveModel::ALL.iter().position(|m| *m == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> CurveModel {
        CurveModel::ALL.get(i).copied().unwrap_or_default()
    }

    pub fn is_four_pl(self) -> bool {
        matches!(self, CurveModel::FourPl | CurveModel::FourPlWeighted)
    }

    /// Short language-neutral code (CLI, issue details).
    pub fn code(self) -> &'static str {
        match self {
            CurveModel::LogLogit => "ols",
            CurveModel::LogLogitWeighted => "wls",
            CurveModel::FourPl => "4pl",
            CurveModel::FourPlWeighted => "4pl-w",
        }
    }

    pub fn parse(s: &str) -> Option<CurveModel> {
        CurveModel::ALL
            .into_iter()
            .find(|m| m.code().eq_ignore_ascii_case(s.trim()))
    }

    /// Short name for narrow tables and reports.
    pub fn short_name(self, lang: crate::Lang) -> &'static str {
        lang.tr(self.short_name_en())
    }

    /// English text (the translation key).
    pub fn short_name_en(self) -> &'static str {
        match self {
            CurveModel::LogLogit => "log-logit (workbook)",
            CurveModel::LogLogitWeighted => "log-logit weighted",
            CurveModel::FourPl => "4-PL",
            CurveModel::FourPlWeighted => "4-PL weighted",
        }
    }

    pub fn name(self, lang: crate::Lang) -> &'static str {
        lang.tr(self.name_en())
    }

    /// English text (the translation key).
    pub fn name_en(self) -> &'static str {
        match self {
            CurveModel::LogLogit => "log-logit, least squares (as in the workbook)",
            CurveModel::LogLogitWeighted => "log-logit, weighted (Poisson counting error)",
            CurveModel::FourPl => "4-PL (four-parameter logistic)",
            CurveModel::FourPlWeighted => "4-PL, weighted 1/cpm²",
        }
    }
}

/// Four-parameter logistic in %B: `%B = bottom + (top − bottom) / (1 + (dose/ec50)^slope)`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FourPl {
    /// %B at dose 0.
    pub top: f64,
    pub slope: f64,
    /// Dose half-way between top and bottom.
    pub ec50: f64,
    /// %B at infinite dose.
    pub bottom: f64,
}

impl FourPl {
    pub fn pct_at(&self, dose: f64) -> f64 {
        if dose <= 0.0 {
            return self.top;
        }
        self.bottom + (self.top - self.bottom) * logistic(self.slope * (dose.ln() - self.ec50.ln()))
    }

    /// Inverse: dose giving `pct`. Outside the curve's range the result is an error
    /// (above the top: below the curve; below the bottom: above the curve).
    pub fn dose_at_pct(&self, pct: f64) -> Computed<f64> {
        if !pct.is_finite() {
            return Computed::fail(Issue::new(IssueCode::NotComputable, "%B"));
        }
        let (lo, hi) = (self.top.min(self.bottom), self.top.max(self.bottom));
        if pct >= hi {
            return Computed::fail(Issue::new(
                IssueCode::AboveB0,
                format!("%B = {pct:.2} ≥ 4-PL {hi:.2}"),
            ));
        }
        if pct <= lo {
            return Computed::fail(Issue::new(
                IssueCode::BelowNsb,
                format!("%B = {pct:.2} ≤ 4-PL {lo:.2}"),
            ));
        }
        let v = (self.top - self.bottom) / (pct - self.bottom) - 1.0;
        if v.is_nan() || v <= 0.0 {
            return Computed::fail(Issue::new(IssueCode::NotComputable, "4-PL"));
        }
        Computed::finite(self.ec50 * v.powf(1.0 / self.slope), "dose")
    }
}

/// `1 / (1 + e^z)` without overflow.
fn logistic(z: f64) -> f64 {
    if z > 0.0 {
        let t = (-z).exp();
        t / (1.0 + t)
    } else {
        1.0 / (1.0 + z.exp())
    }
}

/// Result of a curve fit. `a`, `b`, `r` and their SDs always describe the log-logit line
/// of the points (weighted for [`CurveModel::LogLogitWeighted`]; for the 4-PL models they
/// are the unweighted line, kept for the linearity check `|r|`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Fit {
    /// Intercept.
    pub a: f64,
    /// Slope.
    pub b: f64,
    /// Pearson correlation.
    pub r: f64,
    pub sd_a: f64,
    pub sd_b: f64,
    pub n: usize,
    /// Dose range of the points used (for extrapolation checks).
    pub dose_min: f64,
    pub dose_max: f64,
    /// Model used for readouts.
    #[cfg_attr(feature = "serde", serde(default))]
    pub model: CurveModel,
    /// 4-PL parameters (4-PL models only).
    #[cfg_attr(feature = "serde", serde(default))]
    pub four_pl: Option<FourPl>,
}

/// One calibration point for [`fit_model`]: dose (0 for B0 tubes), cpm and %B.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalPoint {
    pub dose: f64,
    pub cpm: f64,
    pub pct: f64,
}

/// Fit `model` to the standards (`dose > 0`) and, for 4-PL, the B0 tubes (`dose = 0`).
/// Standards must already be valid (0 < %B < 100, dose > 0); others are skipped.
pub fn fit_model(model: CurveModel, standards: &[CalPoint], b0: &[CalPoint]) -> Computed<Fit> {
    let std: Vec<CalPoint> = standards
        .iter()
        .copied()
        .filter(|p| p.dose.is_finite() && p.dose > 0.0 && p.pct > 0.0 && p.pct < 100.0)
        .filter(|p| p.cpm.is_finite())
        .collect();
    let line: Vec<(f64, f64)> = std
        .iter()
        .map(|p| (p.dose.log10(), (p.pct / (100.0 - p.pct)).log10()))
        .collect();
    let ols = fit(&line);
    match model {
        CurveModel::LogLogit => ols,
        CurveModel::LogLogitWeighted => {
            let Some(base) = ols.value else { return ols };
            // var(logit) ∝ var(p)/(p(1−p))², var(p) ∝ cpm (Poisson): w = (p(1−p))² / cpm.
            let w: Vec<f64> = std
                .iter()
                .map(|p| {
                    let q = p.pct / 100.0;
                    if p.cpm > 0.0 {
                        (q * (1.0 - q)).powi(2) / p.cpm
                    } else {
                        0.0
                    }
                })
                .collect();
            match weighted_line(&line, &w) {
                Some((a, b, sd_a, sd_b)) => Computed::ok(Fit {
                    a,
                    b,
                    sd_a,
                    sd_b,
                    model,
                    ..base
                }),
                None => Computed::fail(Issue::new(IssueCode::NoCurve, "weighted fit")),
            }
        }
        CurveModel::FourPl | CurveModel::FourPlWeighted => {
            let Some(base) = ols.value else { return ols };
            let mut data: Vec<(f64, f64, f64)> = Vec::new();
            for p in std.iter().chain(b0.iter().filter(|p| p.dose == 0.0)) {
                if !p.pct.is_finite() {
                    continue;
                }
                let w = if model == CurveModel::FourPlWeighted {
                    if p.cpm > 0.0 {
                        1.0 / (p.cpm * p.cpm)
                    } else {
                        continue;
                    }
                } else {
                    1.0
                };
                data.push((p.dose, p.pct, w));
            }
            match fit_four_pl(&data) {
                Some(f) => Computed::ok(Fit {
                    model,
                    four_pl: Some(f),
                    ..base
                }),
                None => Computed::fail(Issue::new(IssueCode::NoCurve, "4-PL did not converge")),
            }
        }
    }
}

/// Weighted least squares line; returns `(a, b, sd_a, sd_b)`.
fn weighted_line(pts: &[(f64, f64)], w: &[f64]) -> Option<(f64, f64, f64, f64)> {
    let used: Vec<((f64, f64), f64)> = pts
        .iter()
        .copied()
        .zip(w.iter().copied())
        .filter(|(_, w)| w.is_finite() && *w > 0.0)
        .collect();
    let n = used.len();
    if n < 3 {
        return None;
    }
    let sw: f64 = used.iter().map(|(_, w)| w).sum();
    let mx = used.iter().map(|((x, _), w)| w * x).sum::<f64>() / sw;
    let my = used.iter().map(|((_, y), w)| w * y).sum::<f64>() / sw;
    let sxx: f64 = used.iter().map(|((x, _), w)| w * (x - mx).powi(2)).sum();
    let sxy: f64 = used.iter().map(|((x, y), w)| w * (x - mx) * (y - my)).sum();
    if sxx.is_nan() || sxx <= 0.0 {
        return None;
    }
    let b = sxy / sxx;
    let a = my - b * mx;
    let s2 = used
        .iter()
        .map(|((x, y), w)| w * (y - a - b * x).powi(2))
        .sum::<f64>()
        / (n as f64 - 2.0);
    let sd_b = (s2 / sxx).max(0.0).sqrt();
    let sd_a = (s2 * (1.0 / sw + mx * mx / sxx)).max(0.0).sqrt();
    let ok = [a, b, sd_a, sd_b].iter().all(|v| v.is_finite()) && b != 0.0;
    ok.then_some((a, b, sd_a, sd_b))
}

/// Levenberg–Marquardt fit of the 4-PL to `(dose, %B, weight)`; `None` if it fails.
fn fit_four_pl(data: &[(f64, f64, f64)]) -> Option<FourPl> {
    let positive: Vec<&(f64, f64, f64)> = data.iter().filter(|d| d.0 > 0.0).collect();
    let mut doses: Vec<f64> = positive.iter().map(|d| d.0).collect();
    doses.sort_by(f64::total_cmp);
    doses.dedup();
    if data.len() < 5 || doses.len() < 3 {
        return None;
    }
    // Start: top from the dose-0 points (or 100), bottom below the lowest standard.
    let zero: Vec<f64> = data.iter().filter(|d| d.0 == 0.0).map(|d| d.1).collect();
    let top0 = if zero.is_empty() {
        100.0
    } else {
        zero.iter().sum::<f64>() / zero.len() as f64
    };
    let min_pct = positive.iter().map(|d| d.1).fold(f64::INFINITY, f64::min);
    let bottom0 = min_pct - 0.25 * (top0 - min_pct).abs();
    let mid = (top0 + bottom0) / 2.0;
    let near = positive
        .iter()
        .min_by(|a, b| (a.1 - mid).abs().total_cmp(&(b.1 - mid).abs()))?;
    // Parameters: [top, slope, ln ec50, bottom].
    let mut q = [top0, 1.0, near.0.ln(), bottom0];
    let model = |q: &[f64; 4], x: f64| -> (f64, [f64; 4]) {
        if x <= 0.0 {
            return (q[0], [1.0, 0.0, 0.0, 0.0]);
        }
        let u = x.ln() - q[2];
        let s = logistic(q[1] * u);
        let span = q[0] - q[3];
        let ds = s * (1.0 - s);
        (
            q[3] + span * s,
            [s, -span * ds * u, span * ds * q[1], 1.0 - s],
        )
    };
    let sse = |q: &[f64; 4]| -> f64 {
        data.iter()
            .map(|&(x, y, w)| w * (y - model(q, x).0).powi(2))
            .sum()
    };
    let mut cur = sse(&q);
    if !cur.is_finite() {
        return None;
    }
    let mut lambda = 1e-3;
    for _ in 0..500 {
        let mut jtj = [[0.0f64; 4]; 4];
        let mut jtr = [0.0f64; 4];
        for &(x, y, w) in data {
            let (f, g) = model(&q, x);
            let r = y - f;
            for i in 0..4 {
                jtr[i] += w * g[i] * r;
                for j in 0..4 {
                    jtj[i][j] += w * g[i] * g[j];
                }
            }
        }
        let mut improved = false;
        let mut converged = false;
        while lambda < 1e12 {
            let mut m = jtj;
            for (i, row) in m.iter_mut().enumerate() {
                row[i] *= 1.0 + lambda;
            }
            let Some(step) = solve4(m, jtr) else {
                lambda *= 10.0;
                continue;
            };
            let cand = [
                q[0] + step[0],
                q[1] + step[1],
                q[2] + step[2],
                q[3] + step[3],
            ];
            let new = sse(&cand);
            if new.is_finite() && new < cur {
                converged = (cur - new) <= 1e-14 * cur.max(1e-300);
                q = cand;
                cur = new;
                lambda = (lambda / 10.0).max(1e-12);
                improved = true;
                break;
            }
            lambda *= 10.0;
        }
        if !improved || converged {
            break;
        }
    }
    let f = FourPl {
        top: q[0],
        slope: q[1],
        ec50: q[2].exp(),
        bottom: q[3],
    };
    let ok = [f.top, f.slope, f.ec50, f.bottom]
        .iter()
        .all(|v| v.is_finite())
        && f.slope != 0.0
        && f.ec50 > 0.0
        && f.top != f.bottom;
    ok.then_some(f)
}

/// Solve a 4×4 system with partial pivoting; `None` if singular.
fn solve4(mut a: [[f64; 4]; 4], mut b: [f64; 4]) -> Option<[f64; 4]> {
    for c in 0..4 {
        let p = (c..4).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-300 || !a[p][c].is_finite() {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        let pivot = a[c];
        let pb = b[c];
        for r in 0..4 {
            if r != c {
                let f = a[r][c] / pivot[c];
                for (v, p) in a[r].iter_mut().zip(pivot).skip(c) {
                    *v -= f * p;
                }
                b[r] -= f * pb;
            }
        }
    }
    let x = [
        b[0] / a[0][0],
        b[1] / a[1][1],
        b[2] / a[2][2],
        b[3] / a[3][3],
    ];
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// OLS fit of `y = a + b·x` on `(x, y)` points, x = log10(dose).
///
/// One point set is used for every statistic (fixes defect D3).
pub fn fit(points: &[(f64, f64)]) -> Computed<Fit> {
    let pts: Vec<(f64, f64)> = points
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    let n = pts.len();
    if n < 3 {
        return Computed::fail(Issue::new(IssueCode::NoCurve, format!("n = {n} < 3")));
    }
    let nf = n as f64;
    let sx: f64 = pts.iter().map(|p| p.0).sum();
    let sy: f64 = pts.iter().map(|p| p.1).sum();
    let sxy: f64 = pts.iter().map(|p| p.0 * p.1).sum();
    let sxx: f64 = pts.iter().map(|p| p.0 * p.0).sum();
    let syy: f64 = pts.iter().map(|p| p.1 * p.1).sum();
    let dx = nf * sxx - sx * sx;
    let dy = nf * syy - sy * sy;
    if dx.is_nan() || dy.is_nan() || dx <= 0.0 || dy <= 0.0 {
        return Computed::fail(Issue::new(IssueCode::NoCurve, "degenerate standards"));
    }
    let b = (nf * sxy - sx * sy) / dx;
    let a = sy / nf - b * sx / nf;
    let r = (nf * sxy - sx * sy) / (dx * dy).sqrt();
    let sd_b = ((dy / dx) * (1.0 - r * r) / (nf - 2.0)).max(0.0).sqrt();
    let sd_a = (sd_b * sd_b * sxx / nf).sqrt();
    if b == 0.0 || ![a, b, r, sd_a, sd_b].iter().all(|v| v.is_finite()) {
        return Computed::fail(Issue::new(
            IssueCode::NoCurve,
            "slope is zero or not finite",
        ));
    }
    let dose_min = pts
        .iter()
        .map(|p| 10f64.powf(p.0))
        .fold(f64::INFINITY, f64::min);
    let dose_max = pts
        .iter()
        .map(|p| 10f64.powf(p.0))
        .fold(f64::NEG_INFINITY, f64::max);
    Computed::ok(Fit {
        a,
        b,
        r,
        sd_a,
        sd_b,
        n,
        dose_min,
        dose_max,
        model: CurveModel::LogLogit,
        four_pl: None,
    })
}

impl Fit {
    /// Inverse prediction from a logit value: `10^((y − a)/b)`.
    pub fn dose_at_logit(&self, y: f64) -> Computed<f64> {
        Computed::finite(10f64.powf((y - self.a) / self.b), "dose")
    }

    /// Dose at a given %B (ED-p, e.g. B80/B50/B20), using the fitted model.
    pub fn dose_at_pct(&self, pct: f64) -> Computed<f64> {
        match self.four_pl {
            Some(f) => f.dose_at_pct(pct),
            None => logit(pct).and_then(|y| self.dose_at_logit(y)),
        }
    }

    /// Fitted logit(%B) at log10(dose) (chart curve); `None` where it is undefined.
    pub fn logit_at(&self, log_dose: f64) -> Option<f64> {
        match self.four_pl {
            Some(f) => {
                let p = f.pct_at(10f64.powf(log_dose));
                (p > 0.0 && p < 100.0).then(|| (p / (100.0 - p)).log10())
            }
            None => Some(self.a + self.b * log_dose),
        }
        .filter(|v| v.is_finite())
    }

    /// Full readout of a tube (SPREADSHEET_SPEC §4.1) with extrapolation check.
    pub fn readout(&self, cpm: f64, nsb: f64, net: f64) -> Computed<f64> {
        let mut c = pct_b(cpm, nsb, net).and_then(|p| self.dose_at_pct(p));
        if let Some(d) = c.value {
            // Tiny tolerance so the standards themselves are never "extrapolated".
            let tol = 1e-9;
            if d < self.dose_min * (1.0 - tol) || d > self.dose_max * (1.0 + tol) {
                c.push(Issue::new(
                    IssueCode::Extrapolated,
                    format!(
                        "{:.4} ∉ [{}, {}]",
                        d,
                        fmt_g(self.dose_min),
                        fmt_g(self.dose_max)
                    ),
                ));
            }
        }
        c
    }
}

/// Compact number formatting (up to 6 significant decimals, trailing zeros trimmed).
pub fn fmt_g(v: f64) -> String {
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logit_bounds() {
        assert!(logit(100.0).has(IssueCode::AboveB0));
        assert!(logit(120.0).has(IssueCode::AboveB0));
        assert!(logit(0.0).has(IssueCode::BelowNsb));
        assert!((logit(50.0).value.unwrap()).abs() < 1e-15);
    }

    #[test]
    fn too_few_points() {
        assert!(fit(&[(0.0, 1.0), (1.0, 0.0)]).has(IssueCode::NoCurve));
        assert!(fit(&[(1.0, 1.0), (1.0, 0.0), (1.0, 0.5)]).has(IssueCode::NoCurve));
    }

    fn cal(dose: f64, pct: f64) -> CalPoint {
        CalPoint {
            dose,
            cpm: 50.0 + 4.0 * pct,
            pct,
        }
    }

    #[test]
    fn four_pl_recovers_exact_curve() {
        let truth = FourPl {
            top: 98.0,
            slope: 1.1,
            ec50: 9.0,
            bottom: 3.0,
        };
        let doses = [1.25, 2.5, 5.0, 10.0, 20.0, 40.0, 80.0];
        let std: Vec<CalPoint> = doses.iter().map(|&d| cal(d, truth.pct_at(d))).collect();
        let b0 = [cal(0.0, 98.0), cal(0.0, 98.0)];
        for m in [CurveModel::FourPl, CurveModel::FourPlWeighted] {
            let f = fit_model(m, &std, &b0).value.unwrap();
            let p = f.four_pl.unwrap();
            assert!((p.ec50 - 9.0).abs() < 1e-6, "{p:?}");
            assert!((p.slope - 1.1).abs() < 1e-6 && (p.top - 98.0).abs() < 1e-6);
            let d = f.dose_at_pct(truth.pct_at(7.0)).value.unwrap();
            assert!((d - 7.0).abs() < 1e-6);
            // Outside the curve: markers, not numbers.
            assert!(f.dose_at_pct(99.0).has(IssueCode::AboveB0));
            assert!(f.dose_at_pct(2.0).has(IssueCode::BelowNsb));
        }
    }

    #[test]
    fn weighted_line_on_exact_data_equals_ols() {
        // On an exact log-logit line every weighting gives the same line.
        let std: Vec<CalPoint> = [1.0, 2.0, 4.0, 8.0, 16.0]
            .iter()
            .map(|&d: &f64| {
                let y = 0.5 - 1.0 * d.log10();
                let p = 100.0 * 10f64.powf(y) / (1.0 + 10f64.powf(y));
                cal(d, p)
            })
            .collect();
        let w = fit_model(CurveModel::LogLogitWeighted, &std, &[])
            .value
            .unwrap();
        assert!((w.a - 0.5).abs() < 1e-9 && (w.b + 1.0).abs() < 1e-9);
        assert_eq!(w.model, CurveModel::LogLogitWeighted);
    }

    #[test]
    fn models_never_panic_on_bad_input() {
        let bad = [
            cal(f64::NAN, 50.0),
            cal(1.0, f64::INFINITY),
            CalPoint {
                dose: 2.0,
                cpm: -5.0,
                pct: 40.0,
            },
            cal(3.0, 40.0),
            cal(3.0, 40.0),
        ];
        for m in CurveModel::ALL {
            let _ = fit_model(m, &bad, &bad);
            let _ = fit_model(m, &[], &[]);
            let flat: Vec<CalPoint> = (1..8).map(|i| cal(i as f64, 50.0)).collect();
            assert!(fit_model(m, &flat, &[]).value.is_none());
        }
    }

    #[test]
    fn model_codes_roundtrip() {
        for m in CurveModel::ALL {
            assert_eq!(CurveModel::parse(m.code()), Some(m));
            assert_eq!(CurveModel::from_index(m.index()), m);
        }
    }

    #[test]
    fn exact_line() {
        let pts: Vec<(f64, f64)> = (0..5).map(|i| (i as f64, 1.0 - 0.5 * i as f64)).collect();
        let f = fit(&pts).value.unwrap();
        assert!((f.a - 1.0).abs() < 1e-12 && (f.b + 0.5).abs() < 1e-12);
        assert!((f.r + 1.0).abs() < 1e-12);
        assert!(f.sd_b.abs() < 1e-6);
    }
}
