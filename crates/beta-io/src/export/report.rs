//! Renderer-independent report model: the app's equivalent of the `Wydruk` sheet plus the
//! calculation details. CSV, XLSX and HTML exporters all render these tables.

use beta_core::calc::{GroupStats, Results};
use beta_core::diag::max_severity;
use beta_core::{Assay, IssueCode, Lang, Role, Severity};

use crate::text::{issues_text, num, result_unit, sample_value, std_unit, t};

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    /// Numeric value for spreadsheet export (text is used when `None`).
    pub num: Option<f64>,
    pub decimals: usize,
    pub severity: Option<Severity>,
}

impl Cell {
    pub fn text(s: impl Into<String>) -> Cell {
        Cell {
            text: s.into(),
            num: None,
            decimals: 0,
            severity: None,
        }
    }
    pub fn num(v: Option<f64>, decimals: usize) -> Cell {
        Cell {
            text: num(v, decimals),
            num: v.filter(|x| x.is_finite()),
            decimals,
            severity: None,
        }
    }
    pub fn int(v: usize) -> Cell {
        Cell {
            text: v.to_string(),
            num: Some(v as f64),
            decimals: 0,
            severity: None,
        }
    }
    pub fn sev(mut self, s: Option<Severity>) -> Cell {
        self.severity = s;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub id: &'static str,
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    /// Language of the texts (also used for sheet names and the HTML `lang` attribute).
    pub lang: Lang,
    pub title: String,
    pub meta: Vec<(String, String)>,
    pub run_issues: Vec<(Severity, String)>,
    /// Small tables printed on the first page.
    pub head: Vec<Table>,
    pub samples: Table,
    /// Calculation detail tables.
    pub detail: Vec<Table>,
    pub unit: String,
}

fn kv(title: String, id: &'static str, rows: Vec<(String, Cell)>) -> Table {
    Table {
        id,
        title,
        headers: vec![],
        rows: rows
            .into_iter()
            .map(|(k, v)| vec![Cell::text(k), v])
            .collect(),
    }
}

fn group_label(g: &GroupStats, lang: Lang) -> String {
    match g.role {
        Role::Total => t(lang, "Total").to_string(),
        Role::Standard => format!(
            "STD {}",
            num(g.dose, 2).trim_end_matches('0').trim_end_matches('.')
        ),
        r => r.short().to_string(),
    }
}

pub fn build(assay: &Assay, r: &Results, lang: Lang) -> Report {
    let m = &assay.meta;
    let unit = std_unit(m);
    let runit = result_unit(m);
    let mut rep = Report {
        lang,
        title: format!("{} {}", t(lang, "Assay report"), m.run_id),
        unit: unit.clone(),
        ..Default::default()
    };
    for (k, v) in [
        ("Run", m.run_id.clone()),
        (
            "Protocol",
            format!(
                "{} {}",
                m.protocol_no.map(|p| p.to_string()).unwrap_or_default(),
                m.protocol_name
            ),
        ),
        ("Counted", m.counted_at.clone()),
        ("Assay date", m.assay_date.clone()),
        ("Method", m.method.clone()),
        ("Analyte", m.analyte.clone()),
        ("Species", m.species.clone()),
        ("Layout", m.layout.clone()),
        ("Standards unit", unit.clone()),
        ("Result unit", runit.clone()),
        (
            "Molar mass",
            m.molar_mass
                .map(|v| format!("{v} g/mol"))
                .unwrap_or_default(),
        ),
        (
            "Reference curve",
            assay
                .reference
                .as_ref()
                .map(|r| format!("{} ({})", r.run_id, r.source_name))
                .unwrap_or_default(),
        ),
    ] {
        rep.meta
            .push((t(lang, k).to_string(), v.trim().to_string()));
    }
    for i in &r.issues {
        rep.run_issues.push((i.severity, i.describe(lang)));
    }

    // --- head tables ----------------------------------------------------------------------
    let f = r.fit.value;
    let fit_sev = max_severity(&r.fit.issues);
    let model = assay.settings.curve_model;
    // Info about a non-default model must not colour the numbers.
    let fit_sev = fit_sev.filter(|s| *s > Severity::Info);
    let mut rows = vec![(
        t(lang, "Model").to_string(),
        Cell::text(model.short_name(lang))
            .sev((model != beta_core::CurveModel::LogLogit).then_some(Severity::Info)),
    )];
    match f.and_then(|f| f.four_pl) {
        Some(p) => {
            // 4-PL: %B = D + (A − D) / (1 + (dose/C)^B); |r| of the log-logit points kept for QC.
            rows.extend([
                ("N".into(), Cell::num(f.map(|f| f.n as f64), 0).sev(fit_sev)),
                (
                    format!("A ({})", t(lang, "top, %B")),
                    Cell::num(Some(p.top), 4).sev(fit_sev),
                ),
                (
                    format!("B ({})", t(lang, "slope")),
                    Cell::num(Some(p.slope), 6).sev(fit_sev),
                ),
                (
                    format!("C (ED50) [{unit}]"),
                    Cell::num(Some(p.ec50), 4).sev(fit_sev),
                ),
                (
                    format!("D ({})", t(lang, "bottom, %B")),
                    Cell::num(Some(p.bottom), 4).sev(fit_sev),
                ),
                (
                    format!("r ({})", t(lang, "log-logit linearity")),
                    Cell::num(f.map(|f| f.r), 6).sev(fit_sev),
                ),
            ]);
        }
        None => rows.extend([
            ("N".into(), Cell::num(f.map(|f| f.n as f64), 0).sev(fit_sev)),
            ("b".into(), Cell::num(f.map(|f| f.b), 6).sev(fit_sev)),
            ("± SD b".into(), Cell::num(f.map(|f| f.sd_b), 6)),
            ("a".into(), Cell::num(f.map(|f| f.a), 6).sev(fit_sev)),
            ("± SD a".into(), Cell::num(f.map(|f| f.sd_a), 6)),
            ("r".into(), Cell::num(f.map(|f| f.r), 6).sev(fit_sev)),
        ]),
    }
    let title = if model.is_four_pl() {
        format!(
            "{} (%B = D + (A − D) / (1 + (dose/C)^B))",
            t(lang, "Regression parameters")
        )
    } else {
        format!(
            "{} (logit = a + b·log10 dose)",
            t(lang, "Regression parameters")
        )
    };
    rep.head.push(kv(title, "regression", rows));
    rep.head.push(kv(
        format!("{} [{unit}]", t(lang, "Characteristic points")),
        "ed",
        r.ed.iter()
            .map(|e| {
                (
                    format!("B{}", e.pct),
                    Cell::num(e.dose.value, 4).sev(e.dose.severity()),
                )
            })
            .collect(),
    ));
    let b = &r.backfit;
    rep.head.push(kv(
        t(lang, "Standards back-fit").to_string(),
        "backfit",
        vec![
            (t(lang, "Mean c.v. %").into(), Cell::num(b.mean_cv, 2)),
            (t(lang, "SD c.v. %").into(), Cell::num(b.sd_cv, 2)),
            (t(lang, "Mean recovery").into(), Cell::num(b.mean_ratio, 4)),
            (t(lang, "SD recovery").into(), Cell::num(b.sd_ratio, 4)),
            (
                t(lang, "Readout error %").into(),
                Cell::num(b.readout_error_pct, 2),
            ),
        ],
    ));
    let mut qc = Table {
        id: "qc",
        title: t(lang, "QC").into(),
        headers: ["Check", "Value", "Limit", "Status"]
            .iter()
            .map(|h| t(lang, h).to_string())
            .collect(),
        rows: vec![],
    };
    for c in &r.qc {
        let (st, sev) = match c.pass {
            Some(true) => (t(lang, "pass"), None),
            Some(false) => (t(lang, "fail"), Some(Severity::Warning)),
            None => (t(lang, "n/a"), Some(Severity::Info)),
        };
        qc.rows.push(vec![
            Cell::text(c.item.name(lang)),
            Cell::num(c.value, 3).sev(sev),
            Cell::text(c.limit.clone()),
            Cell::text(st).sev(sev),
        ]);
    }
    rep.head.push(qc);

    // --- samples (Wydruk) ------------------------------------------------------------------
    let mut s = Table {
        id: "samples",
        title: format!("{} [{runit}]", t(lang, "Samples")),
        headers: vec![
            t(lang, "Pair").into(),
            t(lang, "Tubes").into(),
            t(lang, "Sample label").into(),
            t(lang, "Description").into(),
            t(lang, "Remarks").into(),
            t(lang, "Dilution").into(),
            "cpm".into(),
            t(lang, "Readout").into(),
            t(lang, "Result").into(),
            "c.v. %".into(),
            t(lang, "Flags").into(),
        ],
        rows: vec![],
    };
    for sr in &r.samples {
        let g = &assay.samples[sr.group];
        let cpm: Vec<String> = sr
            .tubes
            .iter()
            .map(|ti| num(assay.tube(*ti).and_then(|t| t.cpm), 0))
            .collect();
        let per: Vec<String> = sr
            .tubes
            .iter()
            .map(|ti| {
                let tr = r.tube(*ti);
                let excluded = assay.tube(*ti).is_some_and(|t| t.is_excluded());
                let v = num(tr.and_then(|t| t.corrected.value), 3);
                if excluded { format!("({v})") } else { v }
            })
            .collect();
        let sev = sr.mean.severity();
        let cv_sev = sr.mean.has(IssueCode::HighCv).then_some(Severity::Warning);
        let mut result = Cell::num(sr.mean.value, 3).sev(sev);
        result.text = sample_value(sr, 3);
        s.rows.push(vec![
            Cell::int(sr.number),
            Cell::text(
                sr.tubes
                    .iter()
                    .map(|t| t.to_string())
                    .collect::<Vec<_>>()
                    .join("/"),
            ),
            Cell::text(g.label.clone()),
            Cell::text(g.description.clone()),
            Cell::text(g.remarks.clone()),
            Cell::num(
                Some(g.dilution),
                if g.dilution.fract() == 0.0 { 0 } else { 3 },
            ),
            Cell::text(cpm.join(" / ")),
            Cell::text(per.join(" / ")),
            result,
            Cell::num(sr.cv_pct, 1).sev(cv_sev),
            Cell::text(issues_text(&sr.mean.issues, lang)).sev(sev),
        ]);
    }
    rep.samples = s;

    // --- detail tables ---------------------------------------------------------------------
    let mut sum = Table {
        id: "summary",
        title: t(lang, "Summary").into(),
        headers: vec![
            t(lang, "Group").into(),
            "N".into(),
            t(lang, "Mean cpm").into(),
            "c.v. %".into(),
            "% B0".into(),
            "% T".into(),
            "Diff % (tube: %)".into(),
        ],
        rows: vec![],
    };
    let mut groups: Vec<&GroupStats> = vec![&r.total, &r.nsb, &r.b0];
    groups.extend(r.standards.iter());
    if let Some(bl) = &r.blank {
        groups.push(bl);
    }
    for g in groups {
        let sev = g.mean.severity();
        let diffs = g
            .diffs
            .iter()
            .map(|(tb, d)| format!("{tb}: {}", num(*d, 1)))
            .collect::<Vec<_>>()
            .join(", ");
        let cv_sev = g
            .cv_pct
            .filter(|c| *c > assay.settings.max_cv_pct)
            .map(|_| Severity::Warning);
        sum.rows.push(vec![
            Cell::text(group_label(g, lang)),
            Cell::int(g.n).sev(sev),
            Cell::num(g.mean.value, 2).sev(sev),
            Cell::num(g.cv_pct, 2).sev(cv_sev),
            Cell::num(g.pct_b0, 2),
            Cell::num(g.pct_t, 2),
            Cell::text(diffs),
        ]);
    }
    sum.rows.push(vec![
        Cell::text("B0 − NSB"),
        Cell::text(""),
        Cell::num(r.net.value, 2).sev(r.net.severity()),
        Cell::text(""),
        Cell::text(""),
        Cell::num(r.b0_over_t_pct, 2),
        Cell::text(""),
    ]);
    rep.detail.push(sum);

    let mut cur = Table {
        id: "curve",
        title: t(lang, "Calibration curve").into(),
        headers: vec![
            t(lang, "Tube no.").into(),
            t(lang, "Point").into(),
            format!("{} [{unit}]", t(lang, "Dose")),
            "cpm".into(),
            "% B".into(),
            "log10 dose".into(),
            "logit".into(),
            t(lang, "Readout").into(),
            "Delta %".into(),
            "Ratio".into(),
            t(lang, "Issues").into(),
        ],
        rows: vec![],
    };
    for p in &r.points {
        let issues = r.tube(p.tube).map(|t| t.issues.clone()).unwrap_or_default();
        let sev = max_severity(&issues);
        cur.rows.push(vec![
            tube_cell(p.tube).sev(sev),
            Cell::int(p.level),
            Cell::num(p.dose, 2),
            Cell::num(p.cpm, 0),
            Cell::num(p.pct_b.value, 3).sev(p.pct_b.severity()),
            Cell::num(p.log_dose, 4),
            Cell::num(p.logit.value, 4).sev(p.logit.severity()),
            Cell::num(p.backfit.value, 4).sev(p.backfit.severity()),
            Cell::num(p.delta_pct, 2),
            Cell::num(p.ratio, 4),
            Cell::text(issues_text(&issues, lang)).sev(sev),
        ]);
    }
    rep.detail.push(cur);
    rep.detail.push(tubes_table(assay, r, lang));
    rep
}

/// Tube number cell; reference-curve tubes are shown as `R<n>`.
fn tube_cell(index: u32) -> Cell {
    if index >= beta_core::model::REFERENCE_OFFSET {
        Cell::text(beta_core::tube_label(index))
    } else {
        Cell::int(index as usize)
    }
}

pub fn tubes_table(assay: &Assay, r: &Results, lang: Lang) -> Table {
    let unit = std_unit(&assay.meta);
    let runit = result_unit(&assay.meta);
    let mut tb = Table {
        id: "tubes",
        title: t(lang, "Tubes").into(),
        headers: vec![
            t(lang, "Tube no.").into(),
            t(lang, "Position").into(),
            t(lang, "Role").into(),
            t(lang, "Dose").into(),
            "cpm".into(),
            "CCPM1 %".into(),
            "% B".into(),
            format!("{} [{unit}]", t(lang, "Readout")),
            format!("{} [{runit}]", t(lang, "Corrected")),
            t(lang, "Excluded").into(),
            t(lang, "Issues").into(),
        ],
        rows: vec![],
    };
    for tube in &assay.tubes {
        let tr = r.tube(tube.index);
        let issues = tr.map(|t| t.issues.clone()).unwrap_or_default();
        let sev = max_severity(&issues);
        tb.rows.push(vec![
            Cell::int(tube.index as usize).sev(sev),
            Cell::text(tube.position.clone()),
            Cell::text(tube.role.short()),
            Cell::num(tube.dose, 2),
            Cell::num(tube.cpm, 0),
            Cell::num(tube.count_err_pct, 1),
            Cell::num(tr.and_then(|t| t.pct_b), 2),
            Cell::num(tr.and_then(|t| t.readout.value), 4),
            Cell::num(tr.and_then(|t| t.corrected.value), 4),
            Cell::text(tube.excluded.clone().unwrap_or_default()),
            Cell::text(issues_text(&issues, lang)).sev(sev),
        ]);
    }
    tb
}
