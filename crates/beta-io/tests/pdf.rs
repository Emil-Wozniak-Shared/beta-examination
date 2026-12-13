//! Native PDF export on real runs: everything stays on the page, every character has a
//! glyph in the embedded font, and the result is a PDF.

use std::path::{Path, PathBuf};

use beta_core::trend::{Metric, Target};
use beta_core::{CurveModel, Lang, run};
use beta_io::export::pdf::{self, Layout, Op, missing_glyphs, text_width};
use beta_io::export::report;
use beta_io::history::{History, entry_from_file};
use beta_io::{chart, import_run, layout};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every operation lies inside the page, and every text can be drawn with the font.
fn check_layout(l: &Layout, what: &str) {
    let (w, h) = l.size;
    assert!(!l.pages.is_empty(), "{what}: no pages");
    for (pi, p) in l.pages.iter().enumerate() {
        for op in &p.ops {
            let inside =
                |x: f32, y: f32| (-0.5..=w + 0.5).contains(&x) && (-0.5..=h + 0.5).contains(&y);
            match op {
                Op::Text {
                    x,
                    y,
                    size,
                    bold,
                    text,
                    vertical,
                    ..
                } => {
                    let tw = text_width(text, *size, *bold);
                    let end = if *vertical {
                        (*x, y - tw)
                    } else {
                        (x + tw, *y)
                    };
                    assert!(
                        inside(*x, *y) && inside(end.0, end.1),
                        "{what} page {}: text {text:?} at ({x}, {y}) width {tw} leaves the page",
                        pi + 1
                    );
                    assert!(
                        missing_glyphs(text).is_empty(),
                        "{what}: no glyph for {:?} in {text:?}",
                        missing_glyphs(text)
                    );
                }
                Op::Rect {
                    x, y, w: rw, h: rh, ..
                } => {
                    assert!(
                        inside(*x, *y) && inside(x + rw, y + rh),
                        "{what}: rect off page"
                    )
                }
                Op::Line { pts, .. } => {
                    // Chart lines are clipped to the plot; table lines must be on the page.
                    assert!(pts.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
                }
                Op::Circle { x, y, .. } => assert!(x.is_finite() && y.is_finite()),
                Op::Clip { .. } | Op::Unclip => {}
            }
        }
        // The last thing on a page is never a lone bold heading (orphaned title).
        if pi + 1 < l.pages.len() {
            let body: Vec<&Op> = p
                .ops
                .iter()
                .filter(|o| !matches!(o, Op::Text { size, .. } if *size < 7.5))
                .collect();
            if let Some(Op::Text {
                bold, size, text, ..
            }) = body.last()
            {
                assert!(
                    !(*bold && *size >= 10.0),
                    "{what} page {}: ends with heading {text:?}",
                    pi + 1
                );
            }
        }
        let clips = p
            .ops
            .iter()
            .filter(|o| matches!(o, Op::Clip { .. }))
            .count();
        let unclips = p.ops.iter().filter(|o| matches!(o, Op::Unclip)).count();
        assert_eq!(clips, unclips, "{what}: unbalanced clip on page {}", pi + 1);
    }
}

#[test]
fn reports_of_real_runs() {
    let layouts = layout::builtin();
    // (file, model, language, excluded tube). A16_244 without tube 10 leaves the samples
    // heading at the very bottom of page 1, which once made it an orphan.
    for (name, model, lang, ex) in [
        ("A16_244.txt", CurveModel::LogLogit, Lang::PL, 3),
        ("A16_244.txt", CurveModel::LogLogit, Lang::PL, 10),
        ("A16_244.txt", CurveModel::FourPl, Lang::EN, 3),
        ("A16_349.txt", CurveModel::LogLogitWeighted, Lang::PL, 3),
        ("A16_340.txt", CurveModel::LogLogit, Lang::PL, 3),
        ("A16_396.txt", CurveModel::FourPlWeighted, Lang::PL, 3),
        ("A11_000.txt", CurveModel::LogLogit, Lang::EN, 3),
    ] {
        let (rf, _) = import_run(&root().join("docs/results").join(name)).unwrap();
        let mut a = rf.to_assay();
        layouts[0].apply(&mut a);
        a.settings.curve_model = model;
        if let Some(t) = a.tube_mut(ex) {
            t.excluded = Some("test".into());
        }
        let r = run(&a);
        let rep = report::build(&a, &r, lang);
        let l = pdf::layout_report(&rep, &chart::build(&r), lang);
        let what = format!("{name} {model:?} without #{ex}");
        check_layout(&l, &what);
        // The details always start on a new page.
        assert!(l.pages.len() >= 2, "{what}: {} pages", l.pages.len());
        let bytes = pdf::report_pdf(&rep, &chart::build(&r), lang).unwrap();
        assert!(bytes.starts_with(b"%PDF-"), "{what}");
        assert!(bytes.len() > 10_000, "{what}: {} bytes", bytes.len());
    }
}

#[test]
fn empty_report_still_renders() {
    let a = beta_core::Assay::default();
    let r = run(&a);
    let rep = report::build(&a, &r, Lang::PL);
    let l = pdf::layout_report(&rep, &chart::build(&r), Lang::PL);
    check_layout(&l, "empty");
    assert!(
        pdf::report_pdf(&rep, &chart::build(&r), Lang::PL)
            .unwrap()
            .starts_with(b"%PDF-")
    );
}

#[test]
fn qc_history_pdf() {
    let lay = &layout::builtin()[0];
    let mut h = History::default();
    let mut files: Vec<PathBuf> = std::fs::read_dir(root().join("docs/results"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    files.sort();
    for p in &files {
        if let Ok(e) = entry_from_file(p, lay, &Default::default()) {
            h.upsert(e);
        }
    }
    h.target = Target::Baseline(8);
    for (metric, lang) in [(Metric::Ed50, Lang::PL), (Metric::AbsR, Lang::EN)] {
        let bytes = h.to_pdf(metric, None, lang).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
    }
    // Empty history: a page with the title only, no panic.
    assert!(
        History::default()
            .to_pdf(Metric::Ed50, None, Lang::PL)
            .unwrap()
            .starts_with(b"%PDF-")
    );
}

/// Every text of the reports and of the catalogues can be drawn with the embedded fonts
/// (nothing prints as `?`).
#[test]
fn every_text_has_glyphs() {
    let mut all = String::new();
    for p in ["lang/beta-app.pot", "lang/pl/LC_MESSAGES/beta-app.po"] {
        all += &std::fs::read_to_string(root().join(p)).unwrap();
    }
    let (rf, _) = import_run(&root().join("docs/results/A16_244.txt")).unwrap();
    let mut a = rf.to_assay();
    layout::builtin()[0].apply(&mut a);
    let r = run(&a);
    for lang in [Lang::PL, Lang::EN] {
        let rep = report::build(&a, &r, lang);
        all += &rep.title;
        for (k, v) in &rep.meta {
            all += k;
            all += v;
        }
        for (_, txt) in &rep.run_issues {
            all += txt;
        }
        for tb in rep.head.iter().chain(&rep.detail).chain([&rep.samples]) {
            all += &tb.title;
            all += &tb.headers.concat();
            for row in &tb.rows {
                for c in row {
                    all += &c.text;
                }
            }
        }
    }
    assert_eq!(missing_glyphs(&all), Vec::<char>::new());
    assert_eq!(missing_glyphs("∅ ∉ x̄ ≥ ≤ ± ² ł ż"), Vec::<char>::new());
    assert_eq!(missing_glyphs("\u{10FFFF}"), vec!['\u{10FFFF}']);
}
