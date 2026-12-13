//! Beta Examination — Slint desktop application.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bridge;
mod config;
mod history;
mod shot;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use slint::{ComponentHandle, Model, SharedString, VecModel, Weak};

use beta_core::{Assay, Lang, Results, Role, Settings};
use beta_io::export::{csv, html, pdf, xlsx};
use beta_io::{Layout, Project, chart, import_run};

use config::Config;

slint::include_modules!();

struct State {
    assay: Option<Assay>,
    results: Option<Results>,
    raw: String,
    source_name: String,
    project_path: Option<PathBuf>,
    dirty: bool,
    layouts: Vec<Layout>,
    config: Config,
    file_warning: String,
    history: beta_io::history::History,
    history_sel: history::Selection,
}

struct App {
    ui: Weak<AppWindow>,
    state: RefCell<State>,
    tubes: Rc<VecModel<TubeRow>>,
    samples: Rc<VecModel<SampleRow>>,
}

/// (code, display name) of the UI languages: Polish, English, then any `lang/<code>/` catalogue.
fn languages() -> Vec<(&'static str, &'static str)> {
    Lang::available()
}

/// Translate an English UI text generated in Rust (catalogues in `lang/`).
fn tr(l: Lang, en: &str) -> String {
    l.tr(en).to_string()
}

fn message(level: rfd::MessageLevel, title: &str, text: &str) {
    rfd::MessageDialog::new()
        .set_level(level)
        .set_title(title)
        .set_description(text)
        .show();
}

fn open_in_system(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(path).spawn().map(|_| ())
}

impl App {
    fn lang(&self) -> Lang {
        self.state.borrow().config.lang()
    }

    fn set_status(&self, text: &str, severity: i32) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_status(text.into());
            ui.set_status_severity(severity);
        }
    }

    fn error(&self, text: &str) {
        let l = self.lang();
        self.set_status(text, 3);
        message(rfd::MessageLevel::Error, &tr(l, "Error"), text);
    }

    fn last_dir(&self) -> Option<PathBuf> {
        self.state.borrow().config.last_dir.clone()
    }

    fn remember_dir(&self, p: &Path) {
        let mut st = self.state.borrow_mut();
        let p = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        st.config.last_dir = p.parent().map(Path::to_path_buf);
        st.config.save();
    }

    /// Ask before discarding unsaved edits. Returns true when it is OK to continue.
    fn confirm_discard(&self) -> bool {
        if !self.state.borrow().dirty {
            return true;
        }
        let l = self.lang();
        matches!(
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(tr(l, "Unsaved changes"))
                .set_description(tr(
                    l,
                    "The current project has unsaved changes. Discard them?"
                ))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show(),
            rfd::MessageDialogResult::Yes
        )
    }

    /// Mutate the assay, recompute and refresh the UI.
    fn edit(&self, f: impl FnOnce(&mut Assay)) {
        {
            let mut st = self.state.borrow_mut();
            let Some(a) = st.assay.as_mut() else { return };
            f(a);
            st.dirty = true;
        }
        self.refresh();
    }

    fn refresh(&self) {
        self.refresh_run();
        self.refresh_history();
    }

    fn refresh_run(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let mut st = self.state.borrow_mut();
        let lang = st.config.lang();
        let Some(assay) = st.assay.clone() else {
            ui.set_has_assay(false);
            ui.set_window_title("Beta Examination".into());
            return;
        };
        let r = beta_core::run(&assay);
        let rep = bridge::report(&assay, &r, lang);

        ui.set_has_assay(true);
        let name = st
            .project_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| st.source_name.clone());
        ui.set_window_title(
            format!(
                "Beta Examination — {name}{}",
                if st.dirty { " *" } else { "" }
            )
            .into(),
        );
        ui.set_unit(if assay.meta.unit.is_empty() {
            "ng/ml".into()
        } else {
            assay.meta.unit.clone().into()
        });

        // Run tab
        let m = &assay.meta;
        let ro = |k: &str, label: String, v: String| MetaField {
            key: k.into(),
            label: label.into(),
            value: v.into(),
            editable: false,
        };
        let rw = |k: &str, label: String, v: String| MetaField {
            key: k.into(),
            label: label.into(),
            value: v.into(),
            editable: true,
        };
        ui.set_meta(bridge::model(vec![
            ro("file", tr(lang, "File"), st.source_name.clone()),
            ro("run", tr(lang, "Run"), m.run_id.clone()),
            ro(
                "protocol",
                tr(lang, "Protocol"),
                format!(
                    "{} {}",
                    m.protocol_no.map(|p| p.to_string()).unwrap_or_default(),
                    m.protocol_name
                ),
            ),
            ro("counted", tr(lang, "Counted"), m.counted_at.clone()),
            ro("tubes", tr(lang, "Tubes"), assay.tubes.len().to_string()),
            rw("method", tr(lang, "Method"), m.method.clone()),
            rw("analyte", tr(lang, "Analyte"), m.analyte.clone()),
            rw("species", tr(lang, "Species"), m.species.clone()),
            rw("assay_date", tr(lang, "Assay date"), m.assay_date.clone()),
        ]));
        ui.set_layout_names(bridge::model(
            st.layouts
                .iter()
                .map(|l| SharedString::from(l.name.as_str()))
                .collect(),
        ));
        if let Some(i) = st.layouts.iter().position(|l| l.name == assay.meta.layout) {
            ui.set_layout_index(i as i32);
        }
        ui.set_cassettes(bridge::model(bridge::cassettes(&assay, &r)));
        ui.set_file_warning(st.file_warning.clone().into());
        let unit_idx = |u: &str| {
            let u = if u.trim().is_empty() {
                m.unit.as_str()
            } else {
                u
            };
            beta_core::units::UNITS
                .iter()
                .position(|x| *x == u.trim())
                .unwrap_or(0) as i32
        };
        ui.set_std_unit_index(unit_idx(&m.unit));
        ui.set_result_unit_index(unit_idx(&m.result_unit));
        ui.set_molar_mass(m.molar_mass.map(bridge::fmt_g).unwrap_or_default().into());
        ui.set_reference_text(
            assay
                .reference
                .as_ref()
                .map(|r| format!("{} ({})", r.run_id, r.source_name))
                .unwrap_or_default()
                .into(),
        );
        ui.set_suggested_count(
            r.tubes
                .iter()
                .filter(|t| t.index < beta_core::model::REFERENCE_OFFSET)
                .filter(|t| !assay.tube(t.index).is_some_and(|x| x.is_excluded()))
                .filter(|t| {
                    t.issues
                        .iter()
                        .any(|i| i.code == beta_core::IssueCode::ReplicateOutlier)
                })
                .count() as i32,
        );

        // Tubes & samples (in-place updates keep scroll position)
        bridge::update(&self.tubes, bridge::tube_rows(&assay, &r, lang));
        bridge::update(&self.samples, bridge::sample_rows(&assay, &r, lang));

        // Curve tab
        let head = |id: &str| {
            rep.head
                .iter()
                .find(|t| t.id == id)
                .map(bridge::table)
                .unwrap_or_default()
        };
        let detail = |id: &str| {
            rep.detail
                .iter()
                .find(|t| t.id == id)
                .map(bridge::table)
                .unwrap_or_default()
        };
        ui.set_regression(head("regression"));
        ui.set_ed_points(head("ed"));
        ui.set_backfit(head("backfit"));
        ui.set_qc(head("qc"));
        ui.set_summary(detail("summary"));
        ui.set_curve_points(detail("curve"));
        let charts = chart::build(&r);
        ui.set_chart(bridge::chart_data(&charts.calibration));
        ui.set_backfit_chart(bridge::chart_data(&charts.backfit));
        ui.set_run_issues(bridge::model(bridge::run_issues(&rep)));

        // Report tab
        ui.set_report_samples(bridge::table(&rep.samples));

        // Settings tab
        self.fill_settings(&ui, &assay.settings, lang);

        // Status line
        let n_err = r.samples.iter().filter(|s| s.mean.value.is_none()).count();
        let n_warn = r
            .samples
            .iter()
            .filter(|s| s.mean.value.is_some() && s.mean.severity().is_some())
            .count();
        let sev = bridge::sev(r.severity());
        let curve = match r.fit.value {
            Some(f) => format!("r = {:.4}", f.r),
            None => tr(lang, "no curve"),
        };
        ui.set_status(
            format!(
                "{} {} · {curve} · {} {n_err} · {} {n_warn} · {} {}",
                r.samples.len(),
                tr(lang, "samples"),
                tr(lang, "no result:"),
                tr(lang, "with warnings:"),
                tr(lang, "run issues:"),
                r.issues.len()
            )
            .into(),
        );
        ui.set_status_severity(sev);
        st.results = Some(r);
    }

    fn fill_settings(&self, ui: &AppWindow, s: &Settings, lang: Lang) {
        let rows = [
            (tr(lang, "Minimum |r| of regression"), s.min_abs_r),
            (
                tr(lang, "Max c.v. % of replicates (T, NSB, B0, samples)"),
                s.max_cv_pct,
            ),
            (
                tr(lang, "Max |Diff %| of a replicate from its mean"),
                s.max_replicate_diff_pct,
            ),
            (tr(lang, "Max NSB/T %"), s.max_nsb_over_t_pct),
            (tr(lang, "Min B0/T % (net)"), s.min_b0_over_t_pct),
            (tr(lang, "Max B0/T % (net)"), s.max_b0_over_t_pct),
            (tr(lang, "Max readout error %"), s.max_readout_error_pct),
            (
                tr(lang, "Max blank vs NSB difference %"),
                s.max_blank_vs_nsb_pct,
            ),
            (
                tr(lang, "Empty cassette position: cpm below"),
                s.empty_max_cpm,
            ),
        ];
        let fields: Vec<SettingField> = rows
            .iter()
            .map(|(l, v)| SettingField {
                label: l.clone().into(),
                value: bridge::fmt_g(*v).into(),
            })
            .collect();
        let values: Vec<SharedString> = fields.iter().map(|f| f.value.clone()).collect();
        let current: Vec<SharedString> = ui.get_settings().iter().map(|f| f.value).collect();
        if current != values || ui.get_settings().row_count() != fields.len() {
            ui.set_settings(bridge::model(fields));
            ui.set_setting_values(bridge::model(values));
        }
        ui.set_partial_groups(s.use_partial_groups);
        ui.set_outlier_rule_index(s.outlier_rule.index() as i32);
        ui.set_curve_model_index(s.curve_model.index() as i32);
    }

    fn load_run(&self, path: &Path) {
        let l = self.lang();
        match import_run(path) {
            Ok((rf, raw)) => {
                let mut assay = rf.to_assay();
                let mut st = self.state.borrow_mut();
                assay.settings = st.config.settings.clone();
                if let Some(layout) = st.layouts.first() {
                    layout.apply(&mut assay);
                }
                st.file_warning = if rf.plates_consistent == Some(false) {
                    tr(
                        l,
                        "Warning: the PLATES section differs from the COLUMNS table (file edited?). COLUMNS values are used.",
                    )
                } else {
                    String::new()
                };
                st.assay = Some(assay);
                st.raw = raw;
                st.source_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                st.project_path = None;
                st.dirty = true;
            }
            Err(e) => return self.error(&e.to_string()),
        }
        self.remember_dir(path);
        self.refresh();
        self.show_current_profile();
    }

    fn load_project(&self, path: &Path) {
        match Project::load(path) {
            Ok(p) => {
                let mut st = self.state.borrow_mut();
                st.assay = Some(p.assay);
                st.raw = p.raw_file;
                st.source_name = p.source_file_name;
                st.project_path = Some(path.to_path_buf());
                st.dirty = false;
                st.file_warning.clear();
            }
            Err(e) => return self.error(&e.to_string()),
        }
        self.remember_dir(path);
        self.refresh();
        self.show_current_profile();
    }

    /// Fill the profile editor with the layout the assay uses (or the selected one).
    fn show_current_profile(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let idx = {
            let st = self.state.borrow();
            let name = st
                .assay
                .as_ref()
                .map(|a| a.meta.layout.clone())
                .unwrap_or_default();
            st.layouts.iter().position(|l| l.name == name)
        };
        match idx {
            Some(i) => self.show_profile(i),
            None => {
                // Layout not in the list (e.g. edited and not saved): keep the fields,
                // but reflect the grouping actually in use.
                if let Some(a) = self.state.borrow().assay.as_ref()
                    && let Some(g) = a.samples.iter().map(|g| g.tubes.len()).max()
                {
                    ui.set_replicates(g as i32);
                }
            }
        }
    }

    /// Fill the profile editor from layout `idx`.
    fn show_profile(&self, idx: usize) {
        let Some(ui) = self.ui.upgrade() else { return };
        let st = self.state.borrow();
        let Some(l) = st.layouts.get(idx) else { return };
        ui.set_layout_index(idx as i32);
        ui.set_replicates(l.sample_replicates as i32);
        match l.to_profile() {
            Some(p) => {
                ui.set_prof_editable(true);
                ui.set_prof_total(p.total as i32);
                ui.set_prof_nsb(p.nsb as i32);
                ui.set_prof_b0(p.b0 as i32);
                ui.set_prof_std_reps(p.std_replicates as i32);
                ui.set_prof_unused(p.unused as i32);
                ui.set_prof_doses(
                    p.doses
                        .iter()
                        .map(|d| bridge::fmt_g(*d))
                        .collect::<Vec<_>>()
                        .join("; ")
                        .into(),
                );
            }
            None => ui.set_prof_editable(false),
        }
        ui.set_prof_name(l.name.clone().into());
    }

    /// The layout described by the profile editor (the selected layout, if it is not editable).
    fn layout_from_editor(&self) -> Result<Layout, String> {
        let l = self.lang();
        let Some(ui) = self.ui.upgrade() else {
            return Err(String::new());
        };
        let st = self.state.borrow();
        let base = st
            .layouts
            .get(ui.get_layout_index().max(0) as usize)
            .cloned()
            .ok_or_else(|| tr(l, "Choose a layout."))?;
        let reps = ui.get_replicates().max(1) as usize;
        if !ui.get_prof_editable() {
            return Ok(Layout {
                sample_replicates: reps,
                ..base
            });
        }
        let mut doses = Vec::new();
        for part in ui.get_prof_doses().split([';', ' ', '\t']) {
            if part.trim().is_empty() {
                continue;
            }
            match parse_num(part) {
                Some(d) if d > 0.0 => doses.push(d),
                _ => {
                    return Err(format!(
                        "{} \"{}\"",
                        tr(
                            l,
                            "Standard doses must be numbers > 0 separated by semicolons:"
                        ),
                        part.trim()
                    ));
                }
            }
        }
        let name = ui.get_prof_name().trim().to_string();
        let p = beta_io::layout::Profile {
            name: if name.is_empty() {
                base.name.clone()
            } else {
                name
            },
            total: ui.get_prof_total().max(0) as usize,
            nsb: ui.get_prof_nsb().max(0) as usize,
            b0: ui.get_prof_b0().max(0) as usize,
            doses,
            std_replicates: ui.get_prof_std_reps().max(1) as usize,
            unused: ui.get_prof_unused().max(0) as usize,
            sample_replicates: reps,
        };
        Ok(Layout::from_profile(&p, &base))
    }

    fn save_profile(&self) {
        let l = self.lang();
        let layout = match self.layout_from_editor() {
            Ok(x) => x,
            Err(e) => return self.error(&e),
        };
        if layout.name.is_empty() {
            return self.error(&tr(l, "Enter a profile name."));
        }
        if beta_io::layout::builtin()
            .iter()
            .any(|b| b.name == layout.name)
        {
            return self.error(&tr(
                l,
                "This is the name of a built-in layout. Enter a different profile name.",
            ));
        }
        let Some(dir) = config::dir().map(|d| d.join("templates")) else {
            return self.error(&tr(l, "No configuration folder."));
        };
        let path = dir.join(layout.file_name());
        let res = layout.to_toml().map_err(|e| e.to_string()).and_then(|t| {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(&path, t).map_err(|e| e.to_string())
        });
        if let Err(e) = res {
            return self.error(&e);
        }
        let idx = {
            let mut st = self.state.borrow_mut();
            st.layouts = config::layouts();
            st.layouts.iter().position(|x| x.name == layout.name)
        };
        if let Some(ui) = self.ui.upgrade() {
            let names: Vec<SharedString> = self
                .state
                .borrow()
                .layouts
                .iter()
                .map(|x| SharedString::from(x.name.as_str()))
                .collect();
            ui.set_layout_names(bridge::model(names));
        }
        if let Some(i) = idx {
            self.show_profile(i);
        }
        self.set_status(
            &format!("{} {}", tr(l, "Profile saved:"), path.display()),
            0,
        );
    }

    fn save_to(&self, path: PathBuf) {
        let res = {
            let st = self.state.borrow();
            let Some(a) = st.assay.clone() else { return };
            Project::new(st.source_name.clone(), st.raw.clone(), a).save(&path)
        };
        match res {
            Ok(()) => {
                {
                    let mut st = self.state.borrow_mut();
                    st.project_path = Some(path.clone());
                    st.dirty = false;
                }
                self.remember_dir(&path);
                self.refresh();
                let l = self.lang();
                self.set_status(&format!("{} {}", tr(l, "Saved"), path.display()), 0);
            }
            Err(e) => self.error(&e.to_string()),
        }
    }

    fn default_name(&self, ext: &str) -> String {
        let st = self.state.borrow();
        let run = st
            .assay
            .as_ref()
            .map(|a| a.meta.run_id.clone())
            .unwrap_or_default();
        if run.is_empty() {
            format!("beta.{ext}")
        } else {
            format!("{run}.{ext}")
        }
    }

    fn save_dialog(&self, filter_name: &str, ext: &str) -> Option<PathBuf> {
        let mut d = rfd::FileDialog::new()
            .add_filter(filter_name, &[ext])
            .set_file_name(self.default_name(ext));
        if let Some(dir) = self.last_dir() {
            d = d.set_directory(dir);
        }
        let p = d.save_file()?;
        // Some dialogs do not append the extension.
        Some(if p.to_string_lossy().ends_with(&format!(".{ext}")) {
            p
        } else {
            PathBuf::from(format!("{}.{ext}", p.display()))
        })
    }

    fn report(&self) -> Option<(beta_io::export::Report, Results, Lang)> {
        let st = self.state.borrow();
        let a = st.assay.as_ref()?;
        let r = beta_core::run(a);
        let lang = st.config.lang();
        Some((bridge::report(a, &r, lang), r, lang))
    }

    fn export(&self, kind: &str) {
        let Some((rep, r, lang)) = self.report() else {
            return;
        };
        let (name, ext) = match kind {
            "xlsx" => ("Excel", "xlsx"),
            "csv" => ("CSV", "csv"),
            "pdf" => ("PDF", "pdf"),
            _ => ("HTML", "html"),
        };
        let Some(path) = self.save_dialog(name, ext) else {
            return;
        };
        let res = match kind {
            "xlsx" => xlsx::save(&rep, &path),
            "csv" => std::fs::write(&path, csv::table_to_csv(&rep.samples)).map_err(Into::into),
            "pdf" => pdf::save(&rep, &chart::build(&r), lang, &path),
            _ => std::fs::write(&path, html::render(&rep, &chart::build(&r), lang))
                .map_err(Into::into),
        };
        match res {
            Ok(()) => {
                self.remember_dir(&path);
                self.set_status(&format!("{} {}", tr(lang, "Written"), path.display()), 0);
            }
            Err(e) => self.error(&e.to_string()),
        }
    }

    /// Attach the calibration of another run (raw counter file or unmodified project).
    fn use_reference(&self) {
        let mut d = rfd::FileDialog::new().add_filter(
            "MicroBeta / Beta Examination",
            &["txt", "TXT", "p01", "P01", "json"],
        );
        if let Some(dir) = self.last_dir() {
            d = d.set_directory(dir);
        }
        let Some(path) = d.pick_file() else { return };
        let layouts = self.state.borrow().layouts.clone();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let res = if name.ends_with(".json") {
            Project::load(&path).and_then(|p| beta_io::reference::from_project(&p, &layouts))
        } else {
            // A raw file is laid out with the first template that has standards.
            let layout = layouts
                .iter()
                .find(|l| l.blocks.iter().any(|b| b.role == "standard"))
                .cloned();
            match (std::fs::read(&path), layout) {
                (Ok(bytes), Some(l)) => {
                    beta_io::reference::from_run(&String::from_utf8_lossy(&bytes), &name, &l)
                }
                (Err(e), _) => Err(e.into()),
                (_, None) => Err(beta_io::IoError::ReuseRefused(
                    "no layout with standards".into(),
                )),
            }
        };
        match res {
            Ok(curve) => {
                self.remember_dir(&path);
                self.edit(|a| a.reference = Some(curve));
            }
            Err(e) => self.error(&e.to_string()),
        }
    }

    fn show_report(&self) {
        let Some((rep, r, lang)) = self.report() else {
            return;
        };
        let name = self.default_name("html").replace(".html", "-report.html");
        let path = std::env::temp_dir().join(name);
        let res = std::fs::write(&path, html::render(&rep, &chart::build(&r), lang));
        match res.and_then(|_| open_in_system(&path)) {
            Ok(()) => self.set_status(
                &format!("{} {}", tr(lang, "Opened report"), path.display()),
                0,
            ),
            Err(e) => self.error(&format!("{}: {e}", path.display())),
        }
    }
}

fn parse_num(s: &str) -> Option<f64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

fn wire(ui: &AppWindow, app: &Rc<App>) {
    let a = app.clone();
    ui.on_open_run(move || {
        if !a.confirm_discard() {
            return;
        }
        let mut d = rfd::FileDialog::new()
            .add_filter("MicroBeta (*.txt, *.P01)", &["txt", "TXT", "p01", "P01"])
            .add_filter("*", &["*"]);
        if let Some(dir) = a.last_dir() {
            d = d.set_directory(dir);
        }
        if let Some(p) = d.pick_file() {
            a.load_run(&p);
        }
    });
    let a = app.clone();
    ui.on_open_project(move || {
        if !a.confirm_discard() {
            return;
        }
        let mut d = rfd::FileDialog::new().add_filter("Beta Examination", &["json"]);
        if let Some(dir) = a.last_dir() {
            d = d.set_directory(dir);
        }
        if let Some(p) = d.pick_file() {
            a.load_project(&p);
        }
    });
    let a = app.clone();
    ui.on_save_project(move || {
        let existing = a.state.borrow().project_path.clone();
        match existing {
            Some(p) => a.save_to(p),
            None => {
                if let Some(p) = a.save_dialog("Beta Examination", beta_io::project::EXTENSION) {
                    a.save_to(p);
                }
            }
        }
    });
    let a = app.clone();
    ui.on_save_project_as(move || {
        if let Some(p) = a.save_dialog("Beta Examination", beta_io::project::EXTENSION) {
            a.save_to(p);
        }
    });
    let a = app.clone();
    ui.on_export_xlsx(move || a.export("xlsx"));
    let a = app.clone();
    ui.on_export_csv(move || a.export("csv"));
    let a = app.clone();
    ui.on_export_html(move || a.export("html"));
    let a = app.clone();
    ui.on_export_pdf(move || a.export("pdf"));
    let a = app.clone();
    ui.on_show_report(move || a.show_report());

    let a = app.clone();
    ui.on_set_meta(move |key, value| {
        let v = value.to_string();
        a.edit(|asy| {
            let m = &mut asy.meta;
            match key.as_str() {
                "method" => m.method = v,
                "analyte" => m.analyte = v,
                "species" => m.species = v,
                "assay_date" => m.assay_date = v,
                "unit" => m.unit = v,
                _ => {}
            }
        });
    });
    let a = app.clone();
    ui.on_apply_layout(move || match a.layout_from_editor() {
        Ok(l) => a.edit(|asy| l.apply(asy)),
        Err(e) => a.error(&e),
    });
    let a = app.clone();
    ui.on_layout_selected(move |idx| a.show_profile(idx.max(0) as usize));
    let a = app.clone();
    // Changing the replicates regroups the samples at once; roles and doses are kept.
    ui.on_set_replicates(move |v| a.edit(|asy| asy.regroup_samples(v.max(1) as usize)));
    let a = app.clone();
    ui.on_save_profile(move || a.save_profile());
    let a = app.clone();
    ui.on_set_role(move |tube, role| {
        let reps =
            a.ui.upgrade()
                .map(|u| u.get_replicates())
                .unwrap_or(2)
                .max(1) as usize;
        a.edit(|asy| {
            let role = Role::from_index(role.max(0) as usize);
            if let Some(t) = asy.tube_mut(tube as u32) {
                if t.role == role {
                    return;
                }
                t.role = role;
                if role != Role::Standard {
                    t.dose = None;
                }
            }
            asy.regroup_samples(reps);
        });
    });
    let a = app.clone();
    ui.on_set_dose(move |tube, text| {
        let v = parse_num(&text);
        a.edit(|asy| {
            if let Some(t) = asy.tube_mut(tube as u32) {
                t.dose = v;
            }
        });
    });
    let a = app.clone();
    ui.on_set_excluded(move |tube, ex| {
        let l = a.lang();
        a.edit(|asy| {
            if let Some(t) = asy.tube_mut(tube as u32) {
                t.excluded = ex.then(|| {
                    t.excluded
                        .clone()
                        .unwrap_or_else(|| tr(l, "excluded manually"))
                });
            }
        });
    });
    // Clicking a standard on a chart toggles its exclusion (reason: "excluded on the chart").
    let a = app.clone();
    ui.on_chart_point_clicked(move |tube| {
        let l = a.lang();
        let mut now_excluded = false;
        a.edit(|asy| {
            if let Some(t) = asy.tube_mut(tube as u32) {
                t.excluded = match t.excluded {
                    Some(_) => None,
                    None => Some(tr(l, "excluded on the chart")),
                };
                now_excluded = t.excluded.is_some();
            }
        });
        let what = if now_excluded {
            tr(l, "Excluded tube")
        } else {
            tr(l, "Included tube")
        };
        a.set_status(&format!("{what} #{tube}"), 0);
    });
    let a = app.clone();
    ui.on_set_reason(move |tube, text| {
        a.edit(|asy| {
            if let Some(t) = asy.tube_mut(tube as u32)
                && t.excluded.is_some()
            {
                t.excluded = Some(text.to_string());
            }
        });
    });
    let a = app.clone();
    ui.on_set_sample_text(move |g, field, text| {
        a.edit(|asy| {
            if let Some(s) = asy.samples.get_mut(g as usize) {
                let v = text.to_string();
                match field {
                    0 => s.label = v,
                    1 => s.description = v,
                    _ => s.remarks = v,
                }
            }
        });
    });
    let a = app.clone();
    ui.on_set_dilution(move |g, text| {
        let Some(v) = parse_num(&text) else {
            let l = a.lang();
            a.set_status(&tr(l, "Invalid dilution"), 3);
            a.refresh();
            return;
        };
        a.edit(|asy| {
            if let Some(s) = asy.samples.get_mut(g as usize) {
                s.dilution = v;
            }
        });
    });
    let a = app.clone();
    ui.on_apply_dilution(move |from, to, text| {
        let l = a.lang();
        let Some(v) = parse_num(&text) else {
            return a.set_status(&tr(l, "Invalid dilution"), 3);
        };
        let (from, to) = (from.max(1) as usize, to.max(1) as usize);
        a.edit(|asy| {
            for (i, s) in asy.samples.iter_mut().enumerate() {
                if (from..=to).contains(&(i + 1)) {
                    s.dilution = v;
                }
            }
        });
    });
    let a = app.clone();
    ui.on_apply_settings(move |values, partial, rule, model, save_default| {
        let l = a.lang();
        let vals: Vec<Option<f64>> = values.iter().map(|v| parse_num(&v)).collect();
        if vals.len() != 9 || vals.iter().any(Option::is_none) {
            return a.error(&tr(l, "All thresholds must be numbers."));
        }
        let v: Vec<f64> = vals.into_iter().flatten().collect();
        let s = Settings {
            min_abs_r: v[0],
            max_cv_pct: v[1],
            max_replicate_diff_pct: v[2],
            max_nsb_over_t_pct: v[3],
            min_b0_over_t_pct: v[4],
            max_b0_over_t_pct: v[5],
            max_readout_error_pct: v[6],
            max_blank_vs_nsb_pct: v[7],
            empty_max_cpm: v[8],
            use_partial_groups: partial,
            outlier_rule: beta_core::OutlierRule::from_index(rule.max(0) as usize),
            curve_model: beta_core::CurveModel::from_index(model.max(0) as usize),
        };
        if save_default {
            let mut st = a.state.borrow_mut();
            st.config.settings = s.clone();
            st.config.save();
        }
        let reps =
            a.ui.upgrade()
                .map(|u| u.get_replicates())
                .unwrap_or(2)
                .max(1) as usize;
        a.edit(|asy| {
            // Rerun the layout step that depends on a setting: empty-position detection.
            let redetect = asy.settings.empty_max_cpm != s.empty_max_cpm;
            asy.settings = s;
            if redetect {
                asy.redetect_empty_tail();
                asy.regroup_samples(reps);
            }
        });
    });
    let a = app.clone();
    ui.on_set_language(move |idx| {
        let code = languages()
            .get(idx.max(0) as usize)
            .map(|l| l.0)
            .unwrap_or("pl");
        {
            let mut st = a.state.borrow_mut();
            st.config.language = code.to_string();
            st.config.save();
        }
        let _ = slint::select_bundled_translation(code);
        if let Some(ui) = a.ui.upgrade() {
            ui.set_language_index(idx);
        }
        // Force settings labels to be rebuilt in the new language.
        if let Some(ui) = a.ui.upgrade() {
            ui.set_settings(bridge::model(vec![]));
        }
        a.refresh();
    });
    let a = app.clone();
    ui.on_set_units(move |std_idx, res_idx| {
        let get = |i: i32| {
            beta_core::units::UNITS
                .get(i.max(0) as usize)
                .copied()
                .unwrap_or("ng/ml")
        };
        let (su, ru) = (get(std_idx).to_string(), get(res_idx).to_string());
        a.edit(|asy| {
            asy.meta.unit = su.clone();
            asy.meta.result_unit = if ru == su { String::new() } else { ru };
        });
    });
    let a = app.clone();
    ui.on_set_molar_mass(move |text| {
        let v = parse_num(&text).filter(|v| *v > 0.0);
        if v.is_none() && !text.trim().is_empty() {
            let l = a.lang();
            a.set_status(&tr(l, "Invalid molar mass"), 3);
        }
        a.edit(|asy| asy.meta.molar_mass = v);
    });
    let a = app.clone();
    ui.on_use_reference(move || a.use_reference());
    let a = app.clone();
    ui.on_clear_reference(move || a.edit(|asy| asy.reference = None));
    let a = app.clone();
    ui.on_exclude_suggested(move || {
        let l = a.lang();
        let suggestions: Vec<(u32, String)> = {
            let st = a.state.borrow();
            let Some(r) = st.results.as_ref() else { return };
            r.tubes
                .iter()
                .filter(|t| t.index < beta_core::model::REFERENCE_OFFSET)
                .filter_map(|t| {
                    let i = t
                        .issues
                        .iter()
                        .find(|i| i.code == beta_core::IssueCode::ReplicateOutlier)?;
                    Some((
                        t.index,
                        format!("{} ({})", tr(l, "suggested outlier"), i.detail),
                    ))
                })
                .collect()
        };
        a.edit(|asy| {
            for (idx, reason) in suggestions {
                if let Some(t) = asy.tube_mut(idx)
                    && t.excluded.is_none()
                {
                    t.excluded = Some(reason);
                }
            }
        });
    });
}

fn main() -> Result<(), slint::PlatformError> {
    let shot_dir = std::env::var_os("BETA_SCREENSHOT_DIR").map(PathBuf::from);
    let shot_window = shot_dir
        .as_ref()
        .map(|_| shot::install(shot_size().0, shot_size().1, shot_scale()));
    let ui = AppWindow::new()?;
    let config = Config::load();
    let _ = slint::select_bundled_translation(config.language_code());
    ui.set_language_names(bridge::model(
        languages()
            .iter()
            .map(|l| SharedString::from(l.1))
            .collect(),
    ));
    ui.set_language_index(
        languages()
            .iter()
            .position(|l| l.0 == config.language_code())
            .unwrap_or(0) as i32,
    );
    ui.set_unit_names(bridge::model(
        beta_core::units::UNITS
            .iter()
            .map(|u| SharedString::from(*u))
            .collect(),
    ));
    ui.set_app_version(env!("CARGO_PKG_VERSION").into());
    let role_names: Vec<SharedString> = Role::ALL
        .iter()
        .map(|r| SharedString::from(r.short()))
        .collect();
    ui.set_role_names(bridge::model(role_names));

    let tubes = Rc::new(VecModel::<TubeRow>::default());
    let samples = Rc::new(VecModel::<SampleRow>::default());
    ui.set_tubes(tubes.clone().into());
    ui.set_samples(samples.clone().into());

    let app = Rc::new(App {
        ui: ui.as_weak(),
        state: RefCell::new(State {
            assay: None,
            results: None,
            raw: String::new(),
            source_name: String::new(),
            project_path: None,
            dirty: false,
            layouts: config::layouts(),
            config,
            file_warning: String::new(),
            history: history::load(),
            history_sel: history::Selection::default(),
        }),
        tubes,
        samples,
    });
    wire(&ui, &app);
    history::wire(&ui, &app);
    app.refresh();
    let l = app.lang();
    app.set_status(&tr(l, "Ready. Open a counter file (Ctrl+O)."), 0);

    // Optional: open a file passed on the command line.
    if let Some(arg) = std::env::args().nth(1) {
        let p = PathBuf::from(arg);
        if p.to_string_lossy().ends_with(".json") {
            app.load_project(&p);
        } else {
            app.load_run(&p);
        }
    }
    if let (Some(dir), Some(win)) = (shot_dir, shot_window) {
        ui.show()?;
        let _ = std::fs::create_dir_all(&dir);
        for tab in 0..7 {
            ui.set_current_tab(tab);
            if let Err(e) = shot::capture(&win, &dir.join(format!("tab-{tab}.ppm"))) {
                eprintln!("screenshot failed: {e}");
            }
        }
        // Without a file: the QC history opened from the start screen.
        if app.state.borrow().assay.is_none() {
            history::add_screenshot_folder(&app);
            ui.set_history_only(true);
            let _ = shot::capture(&win, &dir.join("history-only.ppm"));
        }
        // Hover readout: `BETA_SCREENSHOT_POINTER=x,y` (logical pixels) on the Curve tab.
        if let Some((x, y)) = std::env::var("BETA_SCREENSHOT_POINTER").ok().and_then(|s| {
            let (x, y) = s.split_once(',')?;
            Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?))
        }) {
            ui.set_current_tab(2);
            let _ = shot::capture(&win, &dir.join("hover-tab-2.ppm"));
            shot::pointer_at(&win, x, y);
            let _ = shot::capture(&win, &dir.join("hover-tab-2.ppm"));
        }
        // Scripted edits through the same callbacks the widgets use (smoke test).
        if app.state.borrow().assay.is_some() {
            // A click on a chart point toggles the exclusion of its tube.
            let excluded = |t: u32| {
                app.state
                    .borrow()
                    .assay
                    .as_ref()
                    .and_then(|a| a.tube(t).map(|x| x.excluded.clone()))
                    .flatten()
            };
            ui.invoke_chart_point_clicked(10);
            ui.set_current_tab(2);
            let _ = shot::capture(&win, &dir.join("chart-click-tab-2.ppm"));
            let after_click = excluded(10);
            ui.invoke_chart_point_clicked(10);
            println!(
                "chart click: tube 10 excluded = {after_click:?}, after second click = {:?}",
                excluded(10)
            );
            ui.invoke_set_excluded(3, true);
            ui.invoke_set_reason(3, "outlier (25.6 %)".into());
            ui.invoke_set_dilution(0, "2".into());
            ui.invoke_set_sample_text(0, 0, "53F".into());
            ui.invoke_set_role(23, Role::Unused.index() as i32);
            for tab in [1, 2, 3] {
                ui.set_current_tab(tab);
                if let Err(e) = shot::capture(&win, &dir.join(format!("edited-tab-{tab}.ppm"))) {
                    eprintln!("screenshot failed: {e}");
                }
            }
            if let Some(r) = &app.state.borrow().results {
                let f = r.fit.value;
                println!(
                    "after edits: b = {:?}, a = {:?}, pair 1 = {:?}",
                    f.map(|f| f.b),
                    f.map(|f| f.a),
                    r.samples.first().and_then(|s| s.mean.value)
                );
            }
            // Reruns and profiles: regroup, re-detect empties, apply a preset profile.
            let summary = |what: &str| {
                let st = app.state.borrow();
                let a = st.assay.as_ref().unwrap();
                let empty = a.tubes.iter().filter(|t| t.role == Role::Empty).count();
                let label = a
                    .samples
                    .first()
                    .map(|g| g.label.clone())
                    .unwrap_or_default();
                println!(
                    "{what}: groups = {}, empty = {empty}, layout = {}, first label = {label:?}, excluded 3 = {}",
                    a.samples.len(),
                    a.meta.layout,
                    a.tube(3).is_some_and(|t| t.is_excluded()),
                );
            };
            ui.set_replicates(3);
            ui.invoke_set_replicates(3);
            summary("replicates 3");
            ui.set_replicates(2);
            ui.invoke_set_replicates(2);
            let mut values: Vec<SharedString> = ui.get_setting_values().iter().collect();
            if let Some(v) = values.get_mut(8) {
                *v = "17".into();
            }
            ui.invoke_apply_settings(bridge::model(values.clone()), true, 1, 0, false);
            summary("empty limit 17");
            // Alternative curve model: 4-PL, then back to the workbook model.
            ui.invoke_apply_settings(bridge::model(values.clone()), true, 1, 2, false);
            for (tab, name) in [(2, "model-4pl-tab-2.ppm"), (6, "model-4pl-tab-6.ppm")] {
                ui.set_current_tab(tab);
                if let Err(e) = shot::capture(&win, &dir.join(name)) {
                    eprintln!("screenshot failed: {e}");
                }
            }
            if let Some(r) = &app.state.borrow().results {
                println!(
                    "4-PL: {:?}, B50 = {:?}",
                    r.fit.value.and_then(|f| f.four_pl),
                    r.ed.iter()
                        .find(|e| e.pct == 50.0)
                        .and_then(|e| e.dose.value)
                );
            }
            ui.invoke_apply_settings(bridge::model(values), true, 1, 0, false);
            ui.invoke_layout_selected(2);
            println!(
                "profile 2 fields: T = {}, NSB = {}, B0 = {}, doses = {}, sample reps = {}",
                ui.get_prof_total(),
                ui.get_prof_nsb(),
                ui.get_prof_b0(),
                ui.get_prof_doses(),
                ui.get_replicates()
            );
            ui.invoke_apply_layout();
            summary("applied profile 2");
            ui.set_current_tab(0);
            if let Err(e) = shot::capture(&win, &dir.join("edited-tab-0.ppm")) {
                eprintln!("screenshot failed: {e}");
            }
            // QC history: the open run plus every counter file in BETA_SCREENSHOT_HISTORY.
            ui.global::<QcHistory>().invoke_add_current();
            history::add_screenshot_folder(&app);
            let g = ui.global::<QcHistory>();
            g.set_target_mode(0);
            g.set_baseline_n("8".into());
            g.invoke_apply_target();
            ui.set_current_tab(5);
            let _ = shot::capture(&win, &dir.join("history-tab-5.ppm"));
            g.set_metric_index(4);
            g.invoke_selection_changed();
            let _ = shot::capture(&win, &dir.join("history-abs-r-tab-5.ppm"));
            {
                let st = app.state.borrow();
                println!(
                    "history: {} runs, metric {:?}, target {:?}",
                    st.history.entries.len(),
                    st.history_sel.metric,
                    st.history.target
                );
            }
        }
        return Ok(());
    }
    ui.run()
}

/// Screenshot scale factor, `BETA_SCREENSHOT_SCALE` (default 1; 2 = HiDPI).
fn shot_scale() -> f32 {
    std::env::var("BETA_SCREENSHOT_SCALE")
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|s| s.is_finite() && *s >= 0.5 && *s <= 4.0)
        .unwrap_or(1.0)
}

/// Screenshot window size in logical pixels, `BETA_SCREENSHOT_SIZE=WxH` (default 1280x820).
fn shot_size() -> (u32, u32) {
    std::env::var("BETA_SCREENSHOT_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1280, 820))
}
