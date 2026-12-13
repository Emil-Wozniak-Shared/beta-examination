//! QC history tab: Levey–Jennings charts across runs (state in the `QcHistory` global).

use std::path::PathBuf;
use std::rc::Rc;

use slint::{ComponentHandle, SharedString};

use beta_core::trend::{Metric, Target};
use beta_io::chart;
use beta_io::history::{Entry, History, entry_from_file};

use crate::{App, AppWindow, Cell, LjLine, LjPt, QcHistory, Tick, bridge, config, parse_num, tr};

/// What the user picked in the history view; kept by value so it survives list changes.
#[derive(Default)]
pub struct Selection {
    /// `None` = all analytes.
    pub analyte: Option<String>,
    pub metric: Option<Metric>,
}

pub fn load() -> History {
    config::history_path()
        .and_then(|p| History::load(&p).ok())
        .unwrap_or_default()
}

impl App {
    fn save_history(&self) {
        let st = self.state.borrow();
        if let Some(p) = config::history_path()
            && let Err(e) = st.history.save(&p)
        {
            drop(st);
            self.error(&format!("{}: {e}", p.display()));
        }
    }

    /// Rebuild the whole view from the history and the current selection.
    pub fn refresh_history(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let g = ui.global::<QcHistory>();
        let mut st = self.state.borrow_mut();
        let lang = st.config.lang();
        g.set_has_assay(st.assay.is_some());

        // Analytes: "All", then each analyte; an analyte that disappeared falls back to all.
        let analytes = st.history.analytes();
        if st
            .history_sel
            .analyte
            .as_ref()
            .is_some_and(|a| !analytes.contains(a))
        {
            st.history_sel.analyte = None;
        }
        // Default to the only analyte so a single-analyte history never warns about mixing.
        if st.history_sel.analyte.is_none() && analytes.len() == 1 {
            st.history_sel.analyte = analytes.first().cloned();
        }
        let mut names = vec![SharedString::from(tr(lang, "All analytes"))];
        names.extend(analytes.iter().map(|a| {
            SharedString::from(if a.is_empty() {
                tr(lang, "(no analyte)")
            } else {
                a.clone()
            })
        }));
        g.set_analyte_names(bridge::model(names));
        let analyte = st.history_sel.analyte.clone();
        g.set_analyte_index(
            analyte
                .as_ref()
                .and_then(|a| analytes.iter().position(|x| x == a))
                .map_or(0, |i| i as i32 + 1),
        );

        let metrics = st.history.metrics(analyte.as_deref());
        if st.history_sel.metric.is_none_or(|m| !metrics.contains(&m)) {
            st.history_sel.metric = metrics.first().copied();
        }
        g.set_metric_names(bridge::model(
            metrics
                .iter()
                .map(|m| SharedString::from(m.name(lang)))
                .collect(),
        ));
        let metric = st.history_sel.metric;
        g.set_metric_index(
            metric
                .and_then(|m| metrics.iter().position(|x| *x == m))
                .unwrap_or(0) as i32,
        );

        let h = &st.history;
        let sel = h.select(analyte.as_deref());
        g.set_run_names(bridge::model(
            sel.iter()
                .map(|(_, e)| SharedString::from(run_name(e)))
                .collect(),
        ));
        if g.get_run_index() as usize >= sel.len() {
            g.set_run_index(sel.len().saturating_sub(1) as i32);
        }

        match h.target {
            Target::Baseline(n) => {
                g.set_target_mode(0);
                g.set_baseline_n(if n == 0 { String::new() } else { n.to_string() }.into());
            }
            Target::Fixed { mean, sd } => {
                g.set_target_mode(1);
                g.set_target_mean(bridge::fmt_g(mean).into());
                g.set_target_sd(bridge::fmt_g(sd).into());
            }
        }

        let Some(metric) = metric.filter(|_| !sel.is_empty()) else {
            g.set_empty(true);
            g.set_points(bridge::model(vec![]));
            g.set_levels(bridge::model(vec![]));
            g.set_y_ticks(bridge::model(vec![]));
            g.set_line("".into());
            return;
        };
        g.set_empty(false);
        let lj = h.chart(metric, analyte.as_deref());
        let c = chart::levey_jennings(&lj);
        // Label every k-th plotted run so ids do not overlap (about 12 labels at most);
        // flagged runs are always labelled.
        let step = c.points.len().div_ceil(12).max(1);
        g.set_points(bridge::model(
            c.points
                .iter()
                .enumerate()
                .map(|(rank, p)| LjPt {
                    x: p.x as f32,
                    y: p.y as f32,
                    severity: bridge::sev(p.severity),
                    label: if rank % step == 0 || p.severity.is_some() {
                        sel.get(p.index)
                            .map(|(_, e)| e.run_id.clone())
                            .unwrap_or_default()
                            .into()
                    } else {
                        SharedString::new()
                    },
                })
                .collect(),
        ));
        g.set_line(c.line_commands(10000.0, 10000.0, 0.0, 0.0).into());
        g.set_levels(bridge::model(
            c.levels
                .iter()
                .map(|l| LjLine {
                    pos: l.pos as f32,
                    k: l.k,
                    label: l.label.clone().into(),
                })
                .collect(),
        ));
        g.set_y_ticks(bridge::model(
            c.y_ticks
                .iter()
                .map(|t| Tick {
                    pos: t.pos as f32,
                    label: t.label.clone().into(),
                })
                .collect(),
        ));
        let (units, _) = h.mixed(analyte.as_deref());
        let unit = match metric {
            Metric::Ed50 | Metric::Ed20 | Metric::Ed80 | Metric::Control(_) if units.len() == 1 => {
                format!(" [{}]", units[0])
            }
            _ => String::new(),
        };
        g.set_y_label(format!("{}{unit}", metric.name(lang)).into());
        g.set_notes(bridge::model(
            h.notes(metric, analyte.as_deref(), lang)
                .into_iter()
                .map(|(s, text)| Cell {
                    text: text.into(),
                    severity: bridge::sev(s),
                    num: false,
                })
                .collect(),
        ));
        g.set_table(bridge::table(&h.table(metric, analyte.as_deref(), lang)));
    }

    fn history_add(&self, entries: Vec<Entry>) {
        let lang = self.lang();
        let (mut added, mut replaced) = (0, 0);
        {
            let mut st = self.state.borrow_mut();
            for e in entries {
                // Show the analyte of what was added last.
                st.history_sel.analyte = Some(e.analyte.clone());
                if st.history.upsert(e) {
                    replaced += 1;
                } else {
                    added += 1;
                }
            }
        }
        self.save_history();
        self.refresh_history();
        self.set_status(
            &format!(
                "{} {added} · {} {replaced}",
                tr(lang, "QC history: added"),
                tr(lang, "updated")
            ),
            0,
        );
    }

    fn history_add_current(&self) {
        let entry = {
            let st = self.state.borrow();
            let Some(a) = st.assay.as_ref() else { return };
            let r = beta_core::run(a);
            let mut e = Entry::from_run(a, &r);
            e.source = st
                .project_path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| st.source_name.clone());
            e
        };
        self.history_add(vec![entry]);
    }

    /// Evaluate counter files (with the first layout and the default settings) or projects.
    fn history_add_files(&self) {
        let lang = self.lang();
        let mut d = rfd::FileDialog::new().add_filter(
            "MicroBeta / Beta Examination",
            &["txt", "TXT", "p01", "P01", "json"],
        );
        if let Some(dir) = self.last_dir() {
            d = d.set_directory(dir);
        }
        let Some(paths) = d.pick_files() else { return };
        let (layout, settings) = {
            let st = self.state.borrow();
            (st.layouts.first().cloned(), st.config.settings.clone())
        };
        let Some(layout) = layout else { return };
        let mut entries = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        for p in &paths {
            match entry_from_file(p, &layout, &settings) {
                Ok(e) => entries.push(e),
                Err(e) => failed.push(format!("{}: {e}", file_name(p))),
            }
        }
        if let Some(p) = paths.first() {
            self.remember_dir(p);
        }
        self.history_add(entries);
        if !failed.is_empty() {
            self.error(&format!(
                "{}\n{}",
                tr(lang, "Some files could not be added:"),
                failed.join("\n")
            ));
        }
    }

    fn history_remove(&self, run_index: usize) {
        {
            let mut st = self.state.borrow_mut();
            let analyte = st.history_sel.analyte.clone();
            let idx = st
                .history
                .select(analyte.as_deref())
                .get(run_index)
                .map(|(i, _)| *i);
            if let Some(i) = idx {
                st.history.remove(i);
            }
        }
        self.save_history();
        self.refresh_history();
    }

    fn history_read_selection(&self, ui: &AppWindow) {
        let g = ui.global::<QcHistory>();
        let mut st = self.state.borrow_mut();
        let analytes = st.history.analytes();
        let ai = g.get_analyte_index();
        st.history_sel.analyte = (ai > 0)
            .then(|| analytes.get(ai as usize - 1).cloned())
            .flatten();
        let metrics = st.history.metrics(st.history_sel.analyte.as_deref());
        st.history_sel.metric = metrics.get(g.get_metric_index().max(0) as usize).copied();
    }

    fn history_apply_target(&self, ui: &AppWindow) {
        let lang = self.lang();
        let g = ui.global::<QcHistory>();
        let target = if g.get_target_mode() == 0 {
            let text = g.get_baseline_n();
            match text.trim() {
                "" => Some(Target::Baseline(0)),
                t => t.parse::<usize>().ok().map(Target::Baseline),
            }
        } else {
            match (
                parse_num(&g.get_target_mean()),
                parse_num(&g.get_target_sd()),
            ) {
                (Some(mean), Some(sd)) if sd > 0.0 => Some(Target::Fixed { mean, sd }),
                _ => None,
            }
        };
        match target {
            Some(t) => {
                self.state.borrow_mut().history.target = t;
                self.save_history();
                self.refresh_history();
            }
            None => self.error(&tr(
                lang,
                "Enter a whole number of runs, or a mean and an SD greater than 0.",
            )),
        }
    }

    /// Export the shown metric: `ext` is `csv`, `html` or `pdf`.
    fn history_export(&self, ext: &'static str) {
        let bytes: Result<Vec<u8>, beta_io::IoError> = {
            let st = self.state.borrow();
            let Some(metric) = st.history_sel.metric else {
                return;
            };
            let lang = st.config.lang();
            let a = st.history_sel.analyte.as_deref();
            match ext {
                "html" => Ok(st.history.to_html(metric, a, lang).into_bytes()),
                "pdf" => st.history.to_pdf(metric, a, lang),
                _ => Ok(
                    beta_io::export::csv::table_to_csv(&st.history.table(metric, a, lang))
                        .into_bytes(),
                ),
            }
        };
        let bytes = match bytes {
            Ok(b) => b,
            Err(e) => return self.error(&e.to_string()),
        };
        let mut d = rfd::FileDialog::new()
            .add_filter(ext.to_uppercase(), &[ext])
            .set_file_name(format!("qc-history.{ext}"));
        if let Some(dir) = self.last_dir() {
            d = d.set_directory(dir);
        }
        let Some(path) = d.save_file() else { return };
        let path = if path.extension().is_some() {
            path
        } else {
            path.with_extension(ext)
        };
        match std::fs::write(&path, bytes) {
            Ok(()) => {
                self.remember_dir(&path);
                let l = self.lang();
                self.set_status(&format!("{} {}", tr(l, "Written"), path.display()), 0);
            }
            Err(e) => self.error(&format!("{}: {e}", path.display())),
        }
    }
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn run_name(e: &Entry) -> String {
    let date = e.counted_at.split(' ').next().unwrap_or_default();
    if date.is_empty() {
        e.run_id.clone()
    } else {
        format!("{} ({date})", e.run_id)
    }
}

pub fn wire(ui: &AppWindow, app: &Rc<App>) {
    let g = ui.global::<QcHistory>();
    let a = app.clone();
    g.on_add_current(move || a.history_add_current());
    let a = app.clone();
    g.on_add_files(move || a.history_add_files());
    let a = app.clone();
    g.on_remove_run(move |i| a.history_remove(i.max(0) as usize));
    let a = app.clone();
    g.on_selection_changed(move || {
        if let Some(ui) = a.ui.upgrade() {
            a.history_read_selection(&ui);
        }
        a.refresh_history();
    });
    let a = app.clone();
    g.on_apply_target(move || {
        if let Some(ui) = a.ui.upgrade() {
            a.history_apply_target(&ui);
        }
    });
    let a = app.clone();
    g.on_export_csv(move || a.history_export("csv"));
    let a = app.clone();
    g.on_export_html(move || a.history_export("html"));
    let a = app.clone();
    g.on_export_pdf(move || a.history_export("pdf"));
}

/// Screenshot script: add every counter file (`*.txt`) in `BETA_SCREENSHOT_HISTORY`.
pub fn add_screenshot_folder(app: &App) {
    let Some(folder) = std::env::var_os("BETA_SCREENSHOT_HISTORY") else {
        return;
    };
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    paths.retain(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("txt")));
    paths.sort();
    let (layout, settings) = {
        let st = app.state.borrow();
        (st.layouts.first().cloned(), st.config.settings.clone())
    };
    let Some(layout) = layout else { return };
    let entries = paths
        .iter()
        .filter_map(|p| entry_from_file(p, &layout, &settings).ok())
        .collect();
    app.history_add(entries);
}
