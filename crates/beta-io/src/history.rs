//! QC history: one summary per run, kept across sessions for Levey–Jennings charts.
//!
//! Entries store the metric values (not the raw data), so the history stays usable when the
//! counter files are moved or deleted. The file is JSON (`qc-history.json` in the app's
//! config folder by default). An entry is identified by run id and source file name. Adding
//! the same run again replaces its entry, so re-evaluating a run updates the history.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use beta_core::trend::{self, LeveyJennings, Metric, Target};
use beta_core::{Assay, Lang, Results, Settings, Severity};

use crate::error::IoError;
use crate::export::report::{Cell, Table};
use crate::layout::Layout;
use crate::project::Project;
use crate::text::t;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Entry {
    pub run_id: String,
    /// Counting timestamp (ISO when the counter file had a parseable one); sorts the history.
    pub counted_at: String,
    /// File name the run was evaluated from.
    pub source: String,
    pub analyte: String,
    /// Unit of the standards (the unit of ED values and controls).
    pub unit: String,
    /// Curve model code (`ols`, `wls`, `4pl`, `4pl-w`).
    pub model: String,
    pub layout: String,
    /// Metric code → value (see [`Metric::code`]).
    pub values: BTreeMap<String, f64>,
    /// Number of QC acceptance checks that failed in this run.
    pub qc_failed: usize,
    /// Run id of the reused curve, when the run had no calibration of its own. Such
    /// entries only keep their control values, so a curve is never counted twice.
    pub reference: Option<String>,
}

impl Entry {
    pub fn from_run(a: &Assay, r: &Results) -> Entry {
        let reference = a.reference.as_ref().map(|c| c.run_id.clone());
        let unit = if a.meta.unit.trim().is_empty() {
            "ng/ml".to_string()
        } else {
            a.meta.unit.trim().to_string()
        };
        Entry {
            run_id: a.meta.run_id.clone(),
            counted_at: a.meta.counted_at.clone(),
            source: a.meta.run_id.clone(),
            analyte: a.meta.analyte.trim().to_string(),
            unit,
            model: a.settings.curve_model.code().to_string(),
            layout: a.meta.layout.clone(),
            values: trend::metrics(r)
                .into_iter()
                .filter(|(m, _)| reference.is_none() || matches!(m, Metric::Control(_)))
                .map(|(m, v)| (m.code(), v))
                .collect(),
            qc_failed: r.qc.iter().filter(|q| q.pass == Some(false)).count(),
            reference,
        }
    }

    pub fn value(&self, m: Metric) -> Option<f64> {
        self.values
            .get(&m.code())
            .copied()
            .filter(|v| v.is_finite())
    }

    fn key(&self) -> (&str, &str) {
        (&self.run_id, &self.source)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub schema_version: u32,
    pub entries: Vec<Entry>,
    /// Target used for the charts; kept with the history so it survives restarts.
    pub target: Target,
}

impl Default for History {
    fn default() -> Self {
        History {
            schema_version: SCHEMA_VERSION,
            entries: vec![],
            target: Target::default(),
        }
    }
}

impl History {
    /// Add or replace (same run id and source) an entry and keep the runs in time order.
    /// Returns `true` when an existing entry was replaced.
    pub fn upsert(&mut self, e: Entry) -> bool {
        let replaced = match self.entries.iter_mut().find(|x| x.key() == e.key()) {
            Some(x) => {
                *x = e;
                true
            }
            None => {
                self.entries.push(e);
                false
            }
        };
        self.entries.sort_by(|a, b| {
            (&a.counted_at, &a.run_id, &a.source).cmp(&(&b.counted_at, &b.run_id, &b.source))
        });
        replaced
    }

    pub fn remove(&mut self, index: usize) -> Option<Entry> {
        (index < self.entries.len()).then(|| self.entries.remove(index))
    }

    /// Distinct analytes in order of first appearance (empty names included as `""`).
    pub fn analytes(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for e in &self.entries {
            if !v.contains(&e.analyte) {
                v.push(e.analyte.clone());
            }
        }
        v
    }

    /// Entries of one analyte (`None` = all), in time order, with their index in `entries`.
    pub fn select(&self, analyte: Option<&str>) -> Vec<(usize, &Entry)> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| analyte.is_none_or(|a| e.analyte == a))
            .collect()
    }

    /// Metrics present in at least one selected entry: the fixed ones, then control levels.
    pub fn metrics(&self, analyte: Option<&str>) -> Vec<Metric> {
        let sel = self.select(analyte);
        let mut controls: Vec<Metric> = sel
            .iter()
            .flat_map(|(_, e)| e.values.keys())
            .filter_map(|k| Metric::parse(k))
            .filter(|m| matches!(m, Metric::Control(_)))
            .collect();
        controls.sort();
        controls.dedup();
        Metric::FIXED
            .into_iter()
            .filter(|m| sel.iter().any(|(_, e)| e.value(*m).is_some()))
            .chain(controls)
            .collect()
    }

    pub fn chart(&self, metric: Metric, analyte: Option<&str>) -> LeveyJennings {
        let values: Vec<Option<f64>> = self
            .select(analyte)
            .iter()
            .map(|(_, e)| e.value(metric))
            .collect();
        trend::levey_jennings(&values, self.target)
    }

    /// Distinct units / curve models among the selected entries: values in different units
    /// or from different models should not share one chart.
    pub fn mixed(&self, analyte: Option<&str>) -> (Vec<String>, Vec<String>) {
        let mut units: Vec<String> = Vec::new();
        let mut models: Vec<String> = Vec::new();
        for (_, e) in self.select(analyte) {
            if !units.contains(&e.unit) {
                units.push(e.unit.clone());
            }
            if !models.contains(&e.model) {
                models.push(e.model.clone());
            }
        }
        (units, models)
    }

    /// Table of the selected runs: identification, the chosen metric with z-score and
    /// Westgard rules, then every other metric.
    pub fn table(&self, metric: Metric, analyte: Option<&str>, lang: Lang) -> Table {
        let lj = self.chart(metric, analyte);
        let metrics = self.metrics(analyte);
        let mut headers: Vec<String> = ["Run", "Counted", "Analyte", "Unit", "Model", "QC failed"]
            .iter()
            .map(|h| t(lang, h).to_string())
            .collect();
        headers.push(metric.name(lang));
        headers.push("z".into());
        headers.push(t(lang, "Westgard rules").to_string());
        headers.extend(
            metrics
                .iter()
                .filter(|m| **m != metric)
                .map(|m| m.name(lang)),
        );
        let rows = self
            .select(analyte)
            .iter()
            .zip(&lj.points)
            .map(|((_, e), p)| {
                let sev = p.severity();
                let mut row = vec![
                    Cell::text(e.run_id.clone()),
                    Cell::text(e.counted_at.clone()),
                    Cell::text(e.analyte.clone()),
                    Cell::text(e.unit.clone()),
                    Cell::text(e.model.clone()),
                    Cell::int(e.qc_failed).sev((e.qc_failed > 0).then_some(Severity::Warning)),
                    Cell::num(p.value, decimals(metric)).sev(sev),
                    Cell::num(p.z, 2).sev(sev),
                    Cell::text(
                        p.rules
                            .iter()
                            .map(|r| r.code())
                            .collect::<Vec<_>>()
                            .join(" "),
                    )
                    .sev(sev),
                ];
                row.extend(
                    metrics
                        .iter()
                        .filter(|m| **m != metric)
                        .map(|m| Cell::num(e.value(*m), decimals(*m))),
                );
                row
            })
            .collect();
        Table {
            id: "history",
            title: format!("{}: {}", t(lang, "QC history"), metric.name(lang)),
            headers,
            rows,
        }
    }

    /// Explanations shown next to the chart: the target, warnings about mixed units or
    /// models, and every Westgard rule that was violated, with the runs.
    pub fn notes(
        &self,
        metric: Metric,
        analyte: Option<&str>,
        lang: Lang,
    ) -> Vec<(Option<Severity>, String)> {
        let lj = self.chart(metric, analyte);
        let sel = self.select(analyte);
        let d = decimals(metric) + 1;
        let mut v: Vec<(Option<Severity>, String)> = Vec::new();
        let n_values = lj.points.iter().filter(|p| p.value.is_some()).count();
        match (lj.mean, lj.sd) {
            (Some(m), Some(sd)) => {
                let source = match self.target {
                    Target::Fixed { .. } => t(lang, "fixed target").to_string(),
                    Target::Baseline(_) => {
                        format!("{} {}", t(lang, "runs in the baseline:"), lj.baseline_n)
                    }
                };
                let cv = lj
                    .cv_pct()
                    .map(|c| format!(", CV {c:.1} %"))
                    .unwrap_or_default();
                v.push((
                    None,
                    format!(
                        "{} x̄ = {m:.d$}, SD = {sd:.d$}{cv} ({source})",
                        t(lang, "Target:")
                    ),
                ));
            }
            _ => v.push((
                Some(Severity::Warning),
                t(
                    lang,
                    "No SD yet: at least 2 different values are needed (baseline or fixed target).",
                )
                .to_string(),
            )),
        }
        v.push((
            None,
            format!(
                "{} {n_values} / {}",
                t(lang, "Runs with a value:"),
                sel.len()
            ),
        ));
        let (units, models) = self.mixed(analyte);
        if units.len() > 1 {
            v.push((
                Some(Severity::Warning),
                format!(
                    "{} {}",
                    t(lang, "Different units in one chart:"),
                    units.join(", ")
                ),
            ));
        }
        if models.len() > 1 {
            v.push((
                Some(Severity::Warning),
                format!(
                    "{} {}",
                    t(lang, "Different curve models in one chart:"),
                    models.join(", ")
                ),
            ));
        }
        if analyte.is_none() && self.analytes().len() > 1 {
            v.push((
                Some(Severity::Warning),
                t(lang, "Several analytes in one chart: choose one analyte.").to_string(),
            ));
        }
        for rule in trend::Rule::ALL {
            let runs: Vec<&str> = sel
                .iter()
                .zip(&lj.points)
                .filter(|(_, p)| p.rules.contains(&rule))
                .map(|((_, e), _)| e.run_id.as_str())
                .collect();
            if !runs.is_empty() {
                v.push((
                    Some(rule.severity()),
                    format!(
                        "{} — {}: {}",
                        rule.code(),
                        rule.description(lang),
                        runs.join(", ")
                    ),
                ));
            }
        }
        if n_values > 0 && lj.points.iter().all(|p| p.rules.is_empty()) && lj.sd.is_some() {
            v.push((None, t(lang, "No Westgard rule violated.").to_string()));
        }
        v
    }

    /// Printable HTML page: chart, notes and table of one metric.
    /// Title of the printed page (and the unit of the metric when all runs share one).
    fn page_title(&self, metric: Metric, analyte: Option<&str>, lang: Lang) -> (String, String) {
        let unit = match metric {
            Metric::Ed50 | Metric::Ed20 | Metric::Ed80 | Metric::Control(_) => {
                let (units, _) = self.mixed(analyte);
                if units.len() == 1 {
                    format!(" [{}]", units[0])
                } else {
                    String::new()
                }
            }
            _ => String::new(),
        };
        let title = format!(
            "{} — {}{unit}{}",
            t(lang, "QC history"),
            metric.name(lang),
            analyte
                .filter(|a| !a.is_empty())
                .map(|a| format!(" ({a})"))
                .unwrap_or_default()
        );
        (title, format!("{}{unit}", metric.name(lang)))
    }

    fn labels(&self, analyte: Option<&str>) -> Vec<String> {
        self.select(analyte)
            .iter()
            .map(|(_, e)| e.run_id.clone())
            .collect()
    }

    /// Printable HTML page: chart, notes and table of one metric.
    pub fn to_html(&self, metric: Metric, analyte: Option<&str>, lang: Lang) -> String {
        let (title, _) = self.page_title(metric, analyte, lang);
        let svg = crate::chart::lj_to_svg(
            &crate::chart::levey_jennings(&self.chart(metric, analyte)),
            &self.labels(analyte),
            900.0,
            380.0,
            &title,
        );
        crate::export::html::render_history(
            &title,
            &self.notes(metric, analyte, lang),
            &svg,
            &self.table(metric, analyte, lang),
            lang,
        )
    }

    /// The same page as PDF (A4 landscape).
    pub fn to_pdf(
        &self,
        metric: Metric,
        analyte: Option<&str>,
        lang: Lang,
    ) -> Result<Vec<u8>, IoError> {
        use crate::export::pdf;
        let (title, y_label) = self.page_title(metric, analyte, lang);
        let layout = pdf::layout_history(
            &title,
            &crate::chart::levey_jennings(&self.chart(metric, analyte)),
            &self.labels(analyte),
            &y_label,
            &self.notes(metric, analyte, lang),
            &self.table(metric, analyte, lang),
            lang,
        );
        pdf::render(&layout, &title, lang)
    }

    pub fn to_json(&self) -> Result<String, IoError> {
        serde_json::to_string_pretty(self).map_err(|e| IoError::Serde(e.to_string()))
    }

    pub fn from_json(s: &str) -> Result<History, IoError> {
        let h: History = serde_json::from_str(s).map_err(|e| IoError::Serde(e.to_string()))?;
        if h.schema_version > SCHEMA_VERSION {
            return Err(IoError::UnsupportedVersion(h.schema_version));
        }
        Ok(h)
    }

    /// Load a history file; a missing file is an empty history.
    pub fn load(path: &Path) -> Result<History, IoError> {
        match std::fs::read_to_string(path) {
            Ok(s) => History::from_json(&s),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(History::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), IoError> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.to_json()?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

/// Decimals used to show a metric.
pub fn decimals(m: Metric) -> usize {
    match m {
        Metric::TotalCpm | Metric::B0Cpm => 0,
        Metric::AbsR => 4,
        _ => 3,
    }
}

/// Evaluate a counter file (with `layout` and `settings`) or a saved project (with its own
/// layout and settings) into a history entry. The source is the file name.
pub fn entry_from_file(
    path: &Path,
    layout: &Layout,
    settings: &Settings,
) -> Result<Entry, IoError> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let is_project = name.to_ascii_lowercase().ends_with(".json");
    let assay = if is_project {
        Project::load(path)?.assay
    } else {
        let (rf, _) = crate::import_run(path)?;
        let mut a = rf.to_assay();
        a.settings = settings.clone();
        layout.apply(&mut a);
        a
    };
    let r = beta_core::run(&assay);
    let mut e = Entry::from_run(&assay, &r);
    e.source = name;
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(run: &str, at: &str, ed50: f64) -> Entry {
        Entry {
            run_id: run.into(),
            counted_at: at.into(),
            source: format!("{run}.txt"),
            analyte: "Kortyzol".into(),
            unit: "ng/ml".into(),
            model: "ols".into(),
            values: [("ed50".to_string(), ed50)].into(),
            ..Default::default()
        }
    }

    #[test]
    fn upsert_sorts_and_replaces() {
        let mut h = History::default();
        assert!(!h.upsert(entry("B", "2016-02-01 10:00", 9.0)));
        assert!(!h.upsert(entry("A", "2016-01-01 10:00", 8.0)));
        assert!(h.upsert(entry("B", "2016-02-01 10:00", 9.5)));
        let ids: Vec<&str> = h.entries.iter().map(|e| e.run_id.as_str()).collect();
        assert_eq!(ids, ["A", "B"]);
        assert_eq!(h.entries[1].value(Metric::Ed50), Some(9.5));
        assert_eq!(h.metrics(None), vec![Metric::Ed50]);
        assert!(h.remove(5).is_none());
        assert_eq!(h.remove(0).unwrap().run_id, "A");
    }

    #[test]
    fn json_roundtrip_and_newer_version() {
        let mut h = History::default();
        h.upsert(entry("A", "x", 1.0));
        h.target = Target::Fixed { mean: 1.0, sd: 0.5 };
        let s = h.to_json().unwrap();
        assert_eq!(History::from_json(&s).unwrap(), h);
        let newer = s.replace("\"schema_version\": 1", "\"schema_version\": 7");
        assert!(matches!(
            History::from_json(&newer),
            Err(IoError::UnsupportedVersion(7))
        ));
        let missing = std::env::temp_dir().join("beta-history-does-not-exist.json");
        assert_eq!(History::load(&missing).unwrap(), History::default());
    }

    #[test]
    fn table_marks_rules() {
        let mut h = History::default();
        for (i, v) in [9.0, 10.0, 11.0, 10.0, 20.0].iter().enumerate() {
            h.upsert(entry(&format!("R{i}"), &format!("2016-01-0{}", i + 1), *v));
        }
        h.target = Target::Baseline(4);
        let tb = h.table(Metric::Ed50, Some("Kortyzol"), Lang::EN);
        assert_eq!(tb.rows.len(), 5);
        assert_eq!(tb.rows[4][8].text, "1-3s");
        assert_eq!(tb.rows[4][8].severity, Some(Severity::Error));
        assert!(
            h.table(Metric::Ed50, Some("other"), Lang::EN)
                .rows
                .is_empty()
        );
    }
}
