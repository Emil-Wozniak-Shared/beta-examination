//! Every text the program generates in Rust must be in the catalogues (`lang/`), so an added
//! language covers reports and messages too, not only the Slint UI.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use beta_core::i18n::audit_missing;
use beta_core::qc::QcItem;
use beta_core::trend::{Metric, Rule};
use beta_core::{CurveModel, IssueCode, Lang, OutlierRule, run};
use beta_io::export::{csv, html, report, xlsx};
use beta_io::history::{Entry, History};
use beta_io::{chart, import_run, layout, reference};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// msgids of a .po/.pot file (header excluded).
fn msgids(path: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(path).unwrap();
    text.lines()
        .filter_map(|l| l.strip_prefix("msgid \""))
        .map(|l| {
            l.trim_end_matches('"')
                .replace("\\\"", "\"")
                .replace("\\\\", "\\")
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// Exercise every report/export path in `lang` over real runs and all models.
fn exercise(lang: Lang) {
    for c in IssueCode::ALL {
        let _ = c.title(lang);
    }
    for q in QcItem::ALL {
        let _ = q.name(lang);
    }
    for m in CurveModel::ALL {
        let _ = (m.name(lang), m.short_name(lang));
    }
    for m in Metric::FIXED.into_iter().chain([Metric::Control(1)]) {
        let _ = m.name(lang);
    }
    for r in Rule::ALL {
        let _ = r.description(lang);
    }
    let layouts = layout::builtin();
    let mut history = History::default();
    for name in [
        "A16_244.txt",
        "A16_340.txt",
        "A16_349.txt",
        "A16_359.txt",
        "A16_367.txt",
    ] {
        let (rf, _) = import_run(&root().join("docs/results").join(name)).unwrap();
        for (mi, model) in CurveModel::ALL.into_iter().enumerate() {
            let mut a = rf.to_assay();
            layouts[mi % layouts.len()].apply(&mut a);
            a.settings.curve_model = model;
            a.settings.outlier_rule = OutlierRule::ALL[mi % OutlierRule::ALL.len()];
            a.meta.result_unit = ["", "nmol/l", "pg/ml", "bogus"][mi].into();
            if let Some(t) = a.tube_mut(3) {
                t.excluded = Some("test".into());
            }
            if name == "A16_340.txt" {
                let raw =
                    std::fs::read_to_string(root().join("tests/fixtures/A16_244.txt")).unwrap();
                a.reference = reference::from_run(&raw, "A16_244.txt", &layouts[0]).ok();
            }
            let r = run(&a);
            let rep = report::build(&a, &r, lang);
            let _ = csv::table_to_csv(&rep.samples);
            let _ = xlsx::to_bytes(&rep).unwrap();
            let _ = html::render(&rep, &chart::build(&r), lang);
            let _ = beta_io::export::pdf::layout_report(&rep, &chart::build(&r), lang);
            let _ = report::tubes_table(&a, &r, lang);
            let mut e = Entry::from_run(&a, &r);
            e.source = format!("{name}/{mi}");
            history.upsert(e);
        }
    }
    assert!(history.metrics(None).len() > 5);
    // Every note: a fixed target, then a baseline that flags runs, and one without an SD.
    history.target = beta_core::trend::Target::Fixed {
        mean: 1.0,
        sd: 0.001,
    };
    for e in history.entries.iter_mut().take(2) {
        e.unit = "pg/ml".into();
        e.model = "4pl".into();
        e.analyte = "other".into();
    }
    let _ = history.notes(Metric::Ed50, None, lang);
    history.target = beta_core::trend::Target::Baseline(0);
    let _ = history.notes(Metric::AbsR, Some("other"), lang);
    let _ = history.notes(Metric::Ed50, Some("nothing"), lang);
    for m in history.metrics(None) {
        let _ = csv::table_to_csv(&history.table(m, None, lang));
        let _ = history.to_html(m, None, lang);
        let _ = history.to_pdf(m, None, lang);
        let _ = history.to_html(m, Some(""), lang);
    }
}

#[test]
fn polish_covers_every_generated_text() {
    let ((), missing) = audit_missing(Lang::PL, || exercise(Lang::PL));
    assert!(
        missing.is_empty(),
        "add these to lang/pl/LC_MESSAGES/beta-app.po: {missing:#?}"
    );
}

/// The GUI's `tr(lang, "…")` calls are not executed by tests, so check them in the source.
#[test]
fn polish_covers_gui_messages() {
    let mut missing = Vec::new();
    let mut checked = 0;
    for file in ["main.rs", "bridge.rs", "config.rs", "history.rs"] {
        let src = std::fs::read_to_string(root().join("crates/beta-app/src").join(file)).unwrap();
        let mut rest = src.as_str();
        while let Some(i) = rest.find("tr(") {
            rest = &rest[i + 3..];
            // tr(<lang expr>, "literal")
            let Some(comma) = rest.find(',') else { break };
            let arg = rest[comma + 1..].trim_start();
            // The language argument is a simple expression: `l`, `lang`, `a.lang()`, `self.lang()`.
            let lang_expr = rest[..comma].trim();
            let simple = !lang_expr.is_empty()
                && lang_expr
                    .chars()
                    .all(|c| c.is_alphanumeric() || "_.()".contains(c));
            if !arg.starts_with('"') || !simple {
                continue;
            }
            let lit = &arg[1..];
            let end = lit
                .char_indices()
                .scan(false, |esc, (i, c)| {
                    let stop = c == '"' && !*esc;
                    *esc = c == '\\' && !*esc;
                    Some((i, stop))
                })
                .find(|(_, stop)| *stop)
                .map(|(i, _)| i)
                .unwrap_or(0);
            let text = lit[..end].replace("\\\"", "\"").replace("\\\\", "\\");
            checked += 1;
            if !Lang::PL.has(&text) {
                missing.push(format!("{file}: {text}"));
            }
        }
    }
    assert!(checked >= 40, "scanner found only {checked} tr() calls");
    assert!(missing.is_empty(), "missing Polish entries: {missing:#?}");
}

#[test]
fn template_and_polish_catalogue_agree() {
    let pot = msgids(&root().join("lang/beta-app.pot"));
    let pl = msgids(&root().join("lang/pl/LC_MESSAGES/beta-app.po"));
    let only_pot: Vec<_> = pot.difference(&pl).collect();
    let only_pl: Vec<_> = pl.difference(&pot).collect();
    assert!(only_pot.is_empty(), "untranslated in pl: {only_pot:#?}");
    assert!(only_pl.is_empty(), "missing in beta-app.pot: {only_pl:#?}");
}

#[test]
fn english_is_identity() {
    let ((), missing) = audit_missing(Lang::EN, || exercise(Lang::EN));
    assert!(missing.is_empty());
    assert_eq!(Lang::EN.tr("Missing cpm"), "Missing cpm");
}

/// Every `@tr("…")` string of the window is in the template (and so, by the test above, in
/// the Polish catalogue).
#[test]
fn slint_strings_are_in_template() {
    let pot = msgids(&root().join("lang/beta-app.pot"));
    let mut missing = Vec::new();
    let mut checked = 0;
    let ui = root().join("crates/beta-app/ui");
    for e in std::fs::read_dir(&ui).unwrap() {
        let src = std::fs::read_to_string(e.unwrap().path()).unwrap();
        for part in src.split("@tr(\"").skip(1) {
            let Some(end) = part.find("\")") else {
                continue;
            };
            let text = part[..end].replace("\\\"", "\"");
            checked += 1;
            if !pot.contains(&text) {
                missing.push(text);
            }
        }
    }
    assert!(checked >= 100, "found only {checked} @tr strings");
    assert!(
        missing.is_empty(),
        "missing in lang/beta-app.pot: {missing:#?}"
    );
}
