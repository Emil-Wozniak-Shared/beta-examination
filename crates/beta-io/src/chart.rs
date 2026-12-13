//! Chart geometry shared by the GUI, the HTML report and the PDF: the two charts of the
//! workbook's `Mel8V09` sheet ("Krzywa kalibracyjna": logit vs log10 dose with the fitted
//! line, its equation and R²; "Błąd odczytu KK": back-fit deviation of every standard tube),
//! and the Levey–Jennings chart of the QC history. Coordinates are normalised to 0..1
//! (x to the right, y downwards).

use beta_core::Results;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointStatus {
    Used,
    Dropped,
    Excluded,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartPoint {
    pub x: f64,
    pub y: f64,
    pub tube: u32,
    pub status: PointStatus,
    /// Values of the point for a hover readout, e.g. `#5 · 1.25 · %B 89.85 · logit 0.947`.
    pub info: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tick {
    /// Normalised position along the axis.
    pub pos: f64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chart {
    pub points: Vec<ChartPoint>,
    /// Fitted curve as polylines of normalised points (a straight log-logit line is one
    /// segment of 2 points; a 4-PL curve is sampled and split where logit is undefined).
    pub curve: Vec<Vec<(f64, f64)>>,
    pub x_ticks: Vec<Tick>,
    pub y_ticks: Vec<Tick>,
    /// Horizontal reference lines (normalised y), e.g. 0 % deviation.
    pub ref_lines: Vec<f64>,
    /// Trendline text like Excel's (`y = -1.0403x + 0.9946   R² = 0.9851`); empty if none.
    pub equation: String,
}

/// Both charts of a run.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Charts {
    /// Calibration curve: logit(%B) against log10 dose.
    pub calibration: Chart,
    /// Back-fit deviation (Delta %) of every standard tube, by standard level.
    pub backfit: Chart,
}

/// Status of a standard on the charts.
fn point_status(r: &Results, p: &beta_core::calc::StandardPoint) -> PointStatus {
    if p.used {
        PointStatus::Used
    } else if r.tube(p.tube).is_some_and(|t| {
        t.issues
            .iter()
            .any(|i| i.code == beta_core::IssueCode::Excluded)
    }) {
        PointStatus::Excluded
    } else {
        PointStatus::Dropped
    }
}

/// Both charts of a run.
pub fn build(r: &Results) -> Charts {
    Charts {
        calibration: calibration(r),
        backfit: backfit(r),
    }
}

/// Number for a hover readout or the equation (at most 4 decimals, no locale).
fn g(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

/// Ticks every `nice_step` between `y0` and `y1`, normalised by `ny`.
fn y_ticks(y0: f64, y1: f64, ny: impl Fn(f64) -> f64) -> Vec<Tick> {
    let step = nice_step(y1 - y0);
    let mut ticks = Vec::new();
    let mut v = (y0 / step).ceil() * step;
    while v <= y1 + 1e-12 && ticks.len() < 20 {
        ticks.push(Tick {
            pos: ny(v),
            label: trim_num((v * 1e6).round() / 1e6),
        });
        v += step;
    }
    ticks
}

/// "Błąd odczytu KK": Delta % = (back-calculated − nominal)·100/nominal of every standard
/// tube (SPREADSHEET_SPEC §4.2, column R) against its level, levels evenly spaced and
/// labelled with the dose; a reference line at 0 %.
pub fn backfit(r: &Results) -> Chart {
    let n_levels = r.points.iter().map(|p| p.level).max().unwrap_or(0);
    let raw: Vec<(usize, f64, &beta_core::calc::StandardPoint)> = r
        .points
        .iter()
        .filter(|p| p.level > 0)
        .filter_map(|p| {
            p.delta_pct
                .filter(|d| d.is_finite())
                .map(|d| (p.level, d, p))
        })
        .collect();
    if raw.is_empty() || n_levels == 0 {
        return Chart::default();
    }
    let (mut y0, mut y1) = raw
        .iter()
        .fold((0.0f64, 0.0f64), |(a, b), p| (a.min(p.1), b.max(p.1)));
    let pad = ((y1 - y0) * 0.08).max(1.0);
    y0 -= pad;
    y1 += pad;
    let nx = |level: usize| (level as f64 - 0.5) / n_levels as f64;
    let ny = |y: f64| 1.0 - (y - y0) / (y1 - y0);
    let points = raw
        .iter()
        .map(|(level, d, p)| ChartPoint {
            x: nx(*level),
            y: ny(*d),
            tube: p.tube,
            status: point_status(r, p),
            info: format!(
                "#{} · {} → {} · Δ {} %",
                p.tube,
                p.dose.map(g).unwrap_or_default(),
                p.backfit.value.map(g).unwrap_or_default(),
                g(*d)
            ),
        })
        .collect();
    let mut x_ticks: Vec<Tick> = Vec::new();
    for level in 1..=n_levels {
        let dose = r
            .points
            .iter()
            .find(|p| p.level == level)
            .and_then(|p| p.dose);
        x_ticks.push(Tick {
            pos: nx(level),
            label: dose.map(trim_num).unwrap_or_else(|| level.to_string()),
        });
    }
    Chart {
        points,
        curve: vec![],
        x_ticks,
        y_ticks: y_ticks(y0, y1, ny),
        ref_lines: vec![ny(0.0)],
        equation: String::new(),
    }
}

fn nice_step(range: f64) -> f64 {
    let raw = range / 5.0;
    let mag = 10f64.powf(raw.log10().floor());
    let n = raw / mag;
    let s = if n < 1.5 {
        1.0
    } else if n < 3.0 {
        2.0
    } else if n < 7.0 {
        5.0
    } else {
        10.0
    };
    s * mag
}

/// "Krzywa kalibracyjna": logit(%B) of every standard tube against log10 dose, with the
/// fitted curve and its equation.
pub fn calibration(r: &Results) -> Chart {
    let mut raw: Vec<(f64, f64, u32, PointStatus, String)> = Vec::new();
    for p in &r.points {
        let (Some(x), Some(y)) = (p.log_dose, p.logit.value) else {
            continue;
        };
        let info = format!(
            "#{} · {} · %B {} · logit {}",
            p.tube,
            p.dose.map(g).unwrap_or_default(),
            p.pct_b.value.map(g).unwrap_or_default(),
            g(y)
        );
        raw.push((x, y, p.tube, point_status(r, p), info));
    }
    if raw.is_empty() {
        return Chart::default();
    }
    let (mut x0, mut x1, mut y0, mut y1) = raw.iter().fold(
        (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ),
        |(a, b, c, d), p| (a.min(p.0), b.max(p.0), c.min(p.1), d.max(p.1)),
    );
    let px = ((x1 - x0) * 0.08).max(0.05);
    let py = ((y1 - y0) * 0.08).max(0.05);
    x0 -= px;
    x1 += px;
    y0 -= py;
    y1 += py;
    let nx = |x: f64| (x - x0) / (x1 - x0);
    let ny = |y: f64| 1.0 - (y - y0) / (y1 - y0);

    let points = raw
        .iter()
        .map(|p| ChartPoint {
            x: nx(p.0),
            y: ny(p.1),
            tube: p.2,
            status: p.3,
            info: p.4.clone(),
        })
        .collect();
    let mut curve: Vec<Vec<(f64, f64)>> = Vec::new();
    if let Some(f) = r.fit.value {
        let samples = if f.four_pl.is_some() { 160 } else { 1 };
        let mut seg: Vec<(f64, f64)> = Vec::new();
        for i in 0..=samples {
            let t = i as f64 / samples as f64;
            match f.logit_at(x0 + t * (x1 - x0)) {
                Some(y) => seg.push((t, ny(y))),
                None if seg.len() > 1 => curve.push(std::mem::take(&mut seg)),
                None => seg.clear(),
            }
        }
        if seg.len() > 1 {
            curve.push(seg);
        }
    }

    // X ticks at standard doses (log scale), labelled with the dose.
    let mut x_ticks: Vec<Tick> = Vec::new();
    for g in &r.standards {
        if let Some(d) = g.dose.filter(|d| *d > 0.0) {
            x_ticks.push(Tick {
                pos: nx(d.log10()),
                label: trim_num(d),
            });
        }
    }
    // Like Excel's trendline label: y = bx + a with R² of the log-logit line; for 4-PL the
    // fitted parameters (the plotted curve) and the same R² as a linearity check.
    let equation = match r.fit.value {
        Some(f) => {
            let r2 = format!("R² = {}", g(f.r * f.r));
            match f.four_pl {
                Some(p) => format!(
                    "4-PL: A = {}, B = {}, C = {}, D = {}   {r2}",
                    g(p.top),
                    g(p.slope),
                    g(p.ec50),
                    g(p.bottom)
                ),
                None => format!(
                    "y = {}x {} {}   {r2}",
                    g(f.b),
                    if f.a < 0.0 { "−" } else { "+" },
                    g(f.a.abs())
                ),
            }
        }
        None => String::new(),
    };
    Chart {
        points,
        curve,
        x_ticks,
        y_ticks: y_ticks(y0, y1, ny),
        ref_lines: vec![],
        equation,
    }
}

impl Chart {
    /// SVG-style path commands for the curve, scaled to `w × h` (no locale involved).
    pub fn curve_commands(&self, w: f64, h: f64, dx: f64, dy: f64) -> String {
        let mut s = String::new();
        for seg in &self.curve {
            for (i, (x, y)) in seg.iter().enumerate() {
                // Clamp far-off values so renderers never see huge numbers.
                let (px, py) = (dx + x * w, dy + y.clamp(-10.0, 11.0) * h);
                s += &format!("{} {:.1} {:.1} ", if i == 0 { "M" } else { "L" }, px, py);
            }
        }
        s.trim_end().to_string()
    }
}

fn trim_num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

/// Standalone SVG rendering (HTML report).
pub fn to_svg(c: &Chart, width: f64, height: f64, x_label: &str, y_label: &str) -> String {
    let (ml, mr, mt, mb) = (50.0, 15.0, 10.0, 40.0);
    let pw = width - ml - mr;
    let ph = height - mt - mb;
    let sx = |x: f64| ml + x * pw;
    let sy = |y: f64| mt + y * ph;
    let mut s = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' font-family='sans-serif' font-size='11'>\
         <rect x='{ml}' y='{mt}' width='{pw}' height='{ph}' fill='none' stroke='#999'/>"
    );
    for t in &c.x_ticks {
        s += &format!(
            "<line x1='{0}' y1='{1}' x2='{0}' y2='{2}' stroke='#ddd'/><text x='{0}' y='{3}' text-anchor='middle'>{4}</text>",
            sx(t.pos),
            mt,
            mt + ph,
            mt + ph + 14.0,
            t.label
        );
    }
    for t in &c.y_ticks {
        s += &format!(
            "<line x1='{0}' y1='{2}' x2='{1}' y2='{2}' stroke='#ddd'/><text x='{3}' y='{4}' text-anchor='end'>{5}</text>",
            ml,
            ml + pw,
            sy(t.pos),
            ml - 4.0,
            sy(t.pos) + 4.0,
            t.label
        );
    }
    for y in &c.ref_lines {
        s += &format!(
            "<line x1='{ml}' x2='{x2}' y1='{yy}' y2='{yy}' stroke='#555' stroke-width='1'/>",
            x2 = ml + pw,
            yy = sy(*y)
        );
    }
    if !c.equation.is_empty() {
        s += &format!(
            "<text x='{}' y='{}' text-anchor='end' fill='#1f5fa8'>{}</text>",
            ml + pw - 4.0,
            mt + 13.0,
            c.equation
        );
    }
    if !c.curve.is_empty() {
        s += &format!(
            "<clipPath id='pa'><rect x='{ml}' y='{mt}' width='{pw}' height='{ph}'/></clipPath>\
             <path clip-path='url(#pa)' d='{}' fill='none' stroke='#1f5fa8' stroke-width='1.5'/>",
            c.curve_commands(pw, ph, ml, mt)
        );
    }
    for p in &c.points {
        let (fill, stroke) = match p.status {
            PointStatus::Used => ("#1f5fa8", "#1f5fa8"),
            PointStatus::Dropped => ("#ffffff", "#c62828"),
            PointStatus::Excluded => ("#ffffff", "#888888"),
        };
        s += &format!(
            "<circle cx='{}' cy='{}' r='4' fill='{fill}' stroke='{stroke}' stroke-width='1.5'><title>{}</title></circle>",
            sx(p.x),
            sy(p.y),
            p.info
        );
    }
    s += &format!(
        "<text x='{}' y='{}' text-anchor='middle'>{x_label}</text>\
         <text transform='translate(12,{}) rotate(-90)' text-anchor='middle'>{y_label}</text></svg>",
        ml + pw / 2.0,
        height - 4.0,
        mt + ph / 2.0
    );
    s
}

/// Levey–Jennings chart geometry: one point per run, horizontal lines at the target mean
/// and ±1/2/3 SD. Normalised like [`Chart`] (0..1, y downwards).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LjChart {
    /// One point per run with a value, evenly spaced in run order (runs without a value are
    /// left out, not shown as gaps); `index` is the run's position in the series.
    pub points: Vec<LjChartPoint>,
    /// Polyline joining consecutive points (gaps are bridged).
    pub line: Vec<(f64, f64)>,
    /// Reference lines: mean (k = 0) and ±k SD; the label is `x̄`, `+2s`, …
    pub levels: Vec<LjLevel>,
    pub y_ticks: Vec<Tick>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LjChartPoint {
    pub x: f64,
    pub y: f64,
    pub index: usize,
    pub severity: Option<beta_core::Severity>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LjLevel {
    pub pos: f64,
    /// Distance from the mean in SD (0 = mean).
    pub k: i32,
    pub label: String,
}

pub fn levey_jennings(lj: &beta_core::trend::LeveyJennings) -> LjChart {
    let vals: Vec<(usize, f64)> = lj
        .points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.value.map(|v| (i, v)))
        .collect();
    if vals.is_empty() {
        return LjChart::default();
    }
    let ks: Vec<i32> = if lj.sd.is_some() {
        (-3..=3).collect()
    } else {
        vec![0]
    };
    let level = |k: i32| {
        lj.mean
            .map(|m| m + k as f64 * lj.sd.unwrap_or(0.0))
            .filter(|v| v.is_finite())
    };
    let ys = vals
        .iter()
        .map(|v| v.1)
        .chain(ks.iter().filter_map(|k| level(*k)));
    let (mut y0, mut y1) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| {
        (a.min(y), b.max(y))
    });
    let pad = ((y1 - y0) * 0.08).max(y0.abs().max(1e-9) * 0.05);
    y0 -= pad;
    y1 += pad;
    let ny = |y: f64| 1.0 - (y - y0) / (y1 - y0);
    // Plotted runs are spread evenly with half a step of margin on both sides.
    let n = vals.len();
    let nx = |rank: usize| (rank as f64 + 0.5) / n as f64;
    let points: Vec<LjChartPoint> = vals
        .iter()
        .enumerate()
        .map(|(rank, &(i, v))| LjChartPoint {
            x: nx(rank),
            y: ny(v),
            index: i,
            severity: lj.points[i].severity(),
        })
        .collect();
    let line = points.iter().map(|p| (p.x, p.y)).collect();
    let levels = ks
        .iter()
        .filter_map(|&k| {
            level(k).map(|v| LjLevel {
                pos: ny(v),
                k,
                label: match k {
                    0 => format!("x̄ {}", trim_num(round6(v))),
                    k => format!("{k:+}s {}", trim_num(round6(v))),
                },
            })
        })
        .collect();
    let step = nice_step(y1 - y0);
    let mut y_ticks = Vec::new();
    let mut v = (y0 / step).ceil() * step;
    while v <= y1 + 1e-12 && y_ticks.len() < 20 {
        y_ticks.push(Tick {
            pos: ny(v),
            label: trim_num(round6(v)),
        });
        v += step;
    }
    LjChart {
        points,
        line,
        levels,
        y_ticks,
    }
}

fn round6(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let mag = 10f64.powi(5 - v.abs().log10().floor() as i32);
    (v * mag).round() / mag
}

impl LjChart {
    /// Path commands of the line joining the runs, scaled to `w × h`.
    pub fn line_commands(&self, w: f64, h: f64, dx: f64, dy: f64) -> String {
        let mut s = String::new();
        if self.line.len() < 2 {
            return s;
        }
        for (i, (x, y)) in self.line.iter().enumerate() {
            s += &format!(
                "{} {:.1} {:.1} ",
                if i == 0 { "M" } else { "L" },
                dx + x * w,
                dy + y * h
            );
        }
        s.trim_end().to_string()
    }
}

/// Standalone SVG of a Levey–Jennings chart; `labels` are the run ids (x axis).
pub fn lj_to_svg(c: &LjChart, labels: &[String], width: f64, height: f64, title: &str) -> String {
    let (ml, mr, mt, mb) = (60.0, 70.0, 24.0, 70.0);
    let pw = width - ml - mr;
    let ph = height - mt - mb;
    let sx = |x: f64| ml + x * pw;
    let sy = |y: f64| mt + y * ph;
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut s = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' font-family='sans-serif' font-size='11'>\
         <text x='{ml}' y='14' font-weight='bold'>{}</text>\
         <rect x='{ml}' y='{mt}' width='{pw}' height='{ph}' fill='none' stroke='#999'/>",
        esc(title)
    );
    for t in &c.y_ticks {
        s += &format!(
            "<text x='{}' y='{}' text-anchor='end'>{}</text>",
            ml - 4.0,
            sy(t.pos) + 4.0,
            t.label
        );
    }
    for l in &c.levels {
        let (color, dash) = match l.k.abs() {
            0 => ("#2e7d32", ""),
            1 => ("#9e9e9e", " stroke-dasharray='2,3'"),
            2 => ("#ef8f00", " stroke-dasharray='6,3'"),
            _ => ("#c62828", " stroke-dasharray='6,3'"),
        };
        s += &format!(
            "<line x1='{ml}' x2='{x2}' y1='{y}' y2='{y}' stroke='{color}'{dash}/>\
             <text x='{tx}' y='{ty}' fill='{color}'>{label}</text>",
            x2 = ml + pw,
            y = sy(l.pos),
            tx = ml + pw + 4.0,
            ty = sy(l.pos) + 4.0,
            label = esc(&l.label)
        );
    }
    if !c.line.is_empty() {
        s += &format!(
            "<path d='{}' fill='none' stroke='#1f5fa8' stroke-width='1.2'/>",
            c.line_commands(pw, ph, ml, mt)
        );
    }
    for p in &c.points {
        let fill = match p.severity {
            Some(beta_core::Severity::Error) => "#c62828",
            Some(beta_core::Severity::Warning) => "#ef8f00",
            _ => "#1f5fa8",
        };
        let label = labels.get(p.index).map(|l| esc(l)).unwrap_or_default();
        s += &format!(
            "<circle cx='{}' cy='{}' r='4' fill='{fill}'><title>{label}</title></circle>\
             <text transform='translate({},{}) rotate(-60)' text-anchor='end' font-size='9'>{label}</text>",
            sx(p.x),
            sy(p.y),
            sx(p.x) + 3.0,
            mt + ph + 8.0
        );
    }
    s += "</svg>";
    s
}

#[cfg(test)]
mod lj_tests {
    use super::*;
    use beta_core::trend::{Target, levey_jennings as lj};

    #[test]
    fn geometry() {
        let c = levey_jennings(&lj(
            &[Some(9.0), None, Some(11.0), Some(10.0)],
            Target::Fixed {
                mean: 10.0,
                sd: 1.0,
            },
        ));
        assert_eq!(c.points.len(), 3);
        assert_eq!(c.levels.len(), 7);
        assert_eq!(c.points[1].index, 2);
        assert!((c.points[1].x - 1.5 / 3.0).abs() < 1e-12);
        let mean = c.levels.iter().find(|l| l.k == 0).unwrap();
        assert!((c.points[2].y - mean.pos).abs() < 1e-12);
        assert!(c.levels.iter().all(|l| (0.0..=1.0).contains(&l.pos)));
        assert!(c.line_commands(100.0, 100.0, 0.0, 0.0).starts_with("M "));
        let svg = lj_to_svg(
            &c,
            &["a".into(), "b".into(), "c<".into(), "d".into()],
            600.0,
            300.0,
            "T",
        );
        assert!(svg.contains("c&lt;") && svg.starts_with("<svg"));
        assert_eq!(
            levey_jennings(&lj(&[None], Target::Baseline(0))),
            LjChart::default()
        );
    }
}
