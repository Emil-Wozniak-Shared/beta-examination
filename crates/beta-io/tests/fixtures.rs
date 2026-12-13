//! Parse every real counter file and run the full pipeline end to end.

use std::path::{Path, PathBuf};

use beta_core::{IssueCode, Lang, run};
use beta_io::export::{csv, html, report, xlsx};
use beta_io::{IoError, chart, import_run, layout};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_result_file_parses_or_is_rejected_cleanly() {
    let dir = root().join("docs/results");
    let mut assays = 0;
    let mut inconsistent = Vec::new();
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        let ext = p
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if ext != "txt" && ext != "p01" {
            continue;
        }
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        match import_run(&p) {
            Ok((rf, _)) => {
                assays += 1;
                let text = std::fs::read_to_string(&p).unwrap();
                let expected = text.lines().filter(|l| l.starts_with(" \tUnk_")).count();
                assert_eq!(rf.rows.len(), expected, "{name}");
                if rf.plates_consistent == Some(false) {
                    inconsistent.push(name.clone());
                }
                // Full pipeline with the default layout must not panic.
                let mut a = rf.to_assay();
                layout::builtin()[0].apply(&mut a);
                let r = run(&a);
                let rep = report::build(&a, &r, Lang::PL);
                let _ = xlsx::to_bytes(&rep).unwrap();
                let _ = html::render(&rep, &chart::build(&r), Lang::PL);
            }
            Err(IoError::NormalizationRun(_)) => {
                assert!(
                    name.starts_with('N'),
                    "{name} wrongly rejected as normalization run"
                );
            }
            Err(e) => panic!("{name}: {e}"),
        }
    }
    assert!(assays >= 60);
    // A16_349.txt was edited by hand: COLUMNS has 980 cpm (tube 7) that PLATES lacks.
    inconsistent.sort();
    assert_eq!(inconsistent, vec!["A16_349.txt".to_string()]);
}

#[test]
fn a16_244_end_to_end() {
    let (rf, _) = import_run(&root().join("tests/fixtures/A16_244.txt")).unwrap();
    assert_eq!(rf.run_id, "A16_244");
    assert_eq!(rf.protocol_no, Some(16));
    assert_eq!(rf.counted_at, "2019-01-18 05:22");
    assert_eq!(rf.rows.len(), 384);
    assert_eq!(rf.plates_consistent, Some(true));

    let mut a = rf.to_assay();
    layout::builtin()[0].apply(&mut a);
    a.tube_mut(3).unwrap().excluded = Some("outlier".into());
    let r = run(&a);
    let f = r.fit.value.unwrap();
    assert!((f.b - -1.04030283575261).abs() < 1e-12);
    assert!((f.a - 0.994582780885827).abs() < 1e-12);

    // Positions 381–384 (≈17 cpm) hold no tube.
    let empty: Vec<u32> = a
        .tubes
        .iter()
        .filter(|t| t.role == beta_core::Role::Empty)
        .map(|t| t.index)
        .collect();
    assert_eq!(empty, vec![381, 382, 383, 384]);
    // Tubes 25..=380 → 178 pairs; the workbook lost pairs 176–178 (defect D7).
    assert_eq!(r.samples.len(), 178);
    let last = r.samples.last().unwrap();
    assert_eq!(last.tubes, vec![379, 380]);
    assert!(last.mean.value.is_some());
    assert!((r.samples[0].mean.value.unwrap() - 11.147517259292).abs() < 1e-9);
    // Pair (371, 372): partial.
    let p = r
        .samples
        .iter()
        .find(|s| s.tubes == vec![371, 372])
        .unwrap();
    assert!(p.mean.has(IssueCode::PartialGroup));
}

#[test]
fn normalization_and_replicate_files() {
    assert!(matches!(
        import_run(&root().join("tests/fixtures/N16.txt")),
        Err(IoError::NormalizationRun(_))
    ));
    let (rf, _) = import_run(&root().join("tests/fixtures/A11_000.txt")).unwrap();
    assert_eq!(rf.rows.len(), 8);
    assert_eq!(rf.skipped_summary_rows, 16);
    let (rf, _) = import_run(&root().join("tests/fixtures/MBETA.P01")).unwrap();
    assert_eq!(rf.rows.len(), 8);
    let (rf, _) = import_run(&root().join("tests/fixtures/A16_349.txt")).unwrap();
    assert_eq!(rf.protocol_name, "COPY_OF_H-3_KORTYZOL_5_MIN");
}

#[test]
fn csv_has_one_line_per_sample() {
    let (rf, _) = import_run(&root().join("tests/fixtures/A16_244.txt")).unwrap();
    let mut a = rf.to_assay();
    layout::builtin()[0].apply(&mut a);
    let r = run(&a);
    let rep = report::build(&a, &r, Lang::EN);
    let c = csv::table_to_csv(&rep.samples);
    assert_eq!(c.lines().count(), 1 + r.samples.len());
}

#[test]
fn curve_reuse_from_run_and_project() {
    use beta_io::{Project, reference};
    let layouts = layout::builtin();
    let raw = std::fs::read_to_string(root().join("tests/fixtures/A16_244.txt")).unwrap();

    // From the raw counter file: always unchanged.
    let curve = reference::from_run(&raw, "A16_244.txt", &layouts[0]).unwrap();
    assert_eq!(curve.run_id, "A16_244");

    // Samples-only run A16_340 evaluated with that curve.
    let (rf, _) = import_run(&root().join("docs/results/A16_340.txt")).unwrap();
    let mut a = rf.to_assay();
    let samples_only = layouts.iter().find(|l| l.blocks.is_empty()).unwrap();
    samples_only.apply(&mut a);
    assert!(run(&a).fit.value.is_none());
    a.reference = Some(curve);
    let r = run(&a);
    assert!(r.fit.value.is_some());
    // A16_340 counts (~600 cpm) lie mostly above A16_244's B0 (455 cpm), so this pairing is
    // scientifically wrong; the mechanics must still give every sample a value or a marker.
    // 144 positions, the last 8 (≈18 cpm) are empty: 68 pairs.
    assert_eq!(r.samples.len(), 68);
    assert!(
        r.samples
            .iter()
            .all(|s| s.mean.value.is_some() || s.out_of_range.is_some())
    );
    // In the QC history the reused curve is not counted again for this run.
    let e = beta_io::history::Entry::from_run(&a, &r);
    assert_eq!(e.reference.as_deref(), Some("A16_244"));
    assert!(
        e.values.keys().all(|k| k.starts_with("control-")),
        "{:?}",
        e.values
    );

    // From an unmodified project: accepted.
    let (rf, _) = import_run(&root().join("tests/fixtures/A16_244.txt")).unwrap();
    let mut src = rf.to_assay();
    layouts[0].apply(&mut src);
    src.samples[0].label = "53F".into(); // sample edits do not touch the curve
    let p = Project::new("A16_244.txt", raw.clone(), src.clone());
    assert!(reference::from_project(&p, &layouts).is_ok());

    // Excluded calibration tube: refused.
    let mut edited = src.clone();
    edited.tube_mut(3).unwrap().excluded = Some("outlier".into());
    let p = Project::new("A16_244.txt", raw.clone(), edited);
    let err = reference::from_project(&p, &layouts)
        .unwrap_err()
        .to_string();
    assert!(err.contains("#3: excluded"), "{err}");

    // Changed dose: refused.
    let mut edited = src.clone();
    edited.tube_mut(9).unwrap().dose = Some(1.0);
    let p = Project::new("A16_244.txt", raw.clone(), edited);
    assert!(reference::from_project(&p, &layouts).is_err());

    // Changed role: refused.
    let mut edited = src;
    edited.tube_mut(25).unwrap().role = beta_core::Role::Standard;
    let p = Project::new("A16_244.txt", raw, edited);
    assert!(reference::from_project(&p, &layouts).is_err());
}

/// The counter reads whole 4×6 cassettes; unfilled positions at the end show only
/// instrument background (11–40 cpm, counting error > 25 %) and are detected as empty.
#[test]
fn empty_cassette_positions_detected_on_real_runs() {
    let expect = [
        ("A16_244.txt", 4), // 381–384
        ("A16_343.txt", 0), // full cassettes
        ("A16_347.txt", 0),
        ("A16_348.txt", 0),
        ("A16_349.txt", 8),
        ("A16_358.txt", 2),
        ("A16_367.txt", 10),
        ("A16_378.txt", 6),
        ("A16_414.txt", 0),
    ];
    for (name, n) in expect {
        let (rf, _) = import_run(&root().join("docs/results").join(name)).unwrap();
        let mut a = rf.to_assay();
        layout::builtin()[0].apply(&mut a);
        let empty: Vec<&beta_core::Tube> = a
            .tubes
            .iter()
            .filter(|t| t.role == beta_core::Role::Empty)
            .collect();
        assert_eq!(empty.len(), n, "{name}");
        // Always a contiguous block at the end, never a calibration tube.
        if let Some(first) = empty.first() {
            assert_eq!(
                empty.last().unwrap().index,
                a.tubes.last().unwrap().index,
                "{name}"
            );
            assert!(
                a.tubes
                    .iter()
                    .filter(|t| t.index >= first.index)
                    .all(|t| t.role == beta_core::Role::Empty),
                "{name}"
            );
        }
        assert!(a.samples.iter().all(|g| {
            g.tubes
                .iter()
                .all(|i| a.tube(*i).unwrap().role == beta_core::Role::Sample)
        }));
    }

    // A16_396 is background only (4 cassettes ≈30 cpm). With the Kortyzol layout its "NSB"
    // tubes are background too, so the NSB cap stops the walk early; at least the whole
    // last cassette is still detected.
    let (rf, _) = import_run(&root().join("docs/results/A16_396.txt")).unwrap();
    let mut a = rf.to_assay();
    layout::builtin()[0].apply(&mut a);
    assert!(
        a.tubes[72..]
            .iter()
            .all(|t| t.role == beta_core::Role::Empty)
    );

    // A16_359: B06 (tube 60, 27 cpm) is empty inside the run → kept, but flagged.
    let (rf, _) = import_run(&root().join("docs/results/A16_359.txt")).unwrap();
    let mut a = rf.to_assay();
    layout::builtin()[0].apply(&mut a);
    assert_eq!(a.tube(60).unwrap().role, beta_core::Role::Sample);
    let r = run(&a);
    assert!(r.tube(60).unwrap().corrected.has(IssueCode::PossiblyEmpty));
    assert!(!r.tube(61).unwrap().corrected.has(IssueCode::PossiblyEmpty));
}

/// QC history over every real run: one entry per assay file, A16_244's ED50 matches the
/// golden value, and normalization runs are rejected rather than added.
#[test]
fn qc_history_from_real_runs() {
    use beta_core::trend::{Metric, Target};
    use beta_io::history::{History, entry_from_file};

    let layout = &layout::builtin()[0];
    let mut h = History::default();
    let mut rejected = 0;
    let mut files: Vec<PathBuf> = std::fs::read_dir(root().join("docs/results"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    files.sort();
    for p in &files {
        match entry_from_file(p, layout, &Default::default()) {
            Ok(e) => assert!(!h.upsert(e), "{p:?} added twice"),
            Err(_) => rejected += 1,
        }
    }
    assert_eq!(h.entries.len() + rejected, files.len());
    assert!(h.entries.len() >= 50, "{}", h.entries.len());
    // Time order.
    assert!(
        h.entries
            .windows(2)
            .all(|w| w[0].counted_at <= w[1].counted_at)
    );
    let e = h.entries.iter().find(|e| e.run_id == "A16_244").unwrap();
    assert!((e.value(Metric::Ed50).unwrap() - 8.6666).abs() < 1e-3);
    // Re-adding replaces instead of duplicating.
    let n = h.entries.len();
    assert!(
        h.upsert(
            entry_from_file(
                &root().join("docs/results/A16_244.txt"),
                layout,
                &Default::default()
            )
            .unwrap()
        )
    );
    assert_eq!(h.entries.len(), n);

    h.target = Target::Baseline(20);
    let lj = h.chart(Metric::Ed50, None);
    assert_eq!(lj.points.len(), n);
    // Only 12 runs have a curve with the default layout; the others are gaps.
    let with_curve = h
        .entries
        .iter()
        .filter(|e| e.value(Metric::Ed50).is_some())
        .count();
    assert_eq!(lj.baseline_n, with_curve.min(20));
    assert_eq!(
        lj.points.iter().filter(|p| p.value.is_some()).count(),
        with_curve
    );
    let tb = h.table(Metric::Ed50, None, Lang::PL);
    assert_eq!(tb.rows.len(), n);
    let csv = csv::table_to_csv(&tb);
    assert!(csv.lines().count() > n);
}

/// Both charts of the workbook's Mel8V09 sheet, from a real run: the calibration curve with
/// its trendline text, and the back-fit deviation ("Błąd odczytu KK") of every standard tube.
#[test]
fn charts_of_a16_244() {
    let (rf, _) = import_run(&root().join("tests/fixtures/A16_244.txt")).unwrap();
    let mut a = rf.to_assay();
    layout::builtin()[0].apply(&mut a);
    a.tube_mut(10).unwrap().excluded = Some("test".into());
    let r = run(&a);
    let c = chart::build(&r);

    let cal = &c.calibration;
    assert_eq!(cal.points.len(), 14);
    let f = r.fit.value.unwrap();
    assert!(
        cal.equation.starts_with(&format!("y = {:.4}x + ", f.b)),
        "{}",
        cal.equation
    );
    assert!(
        cal.equation.contains(
            &format!("R² = {:.4}", f.r * f.r)
                .trim_end_matches('0')
                .to_string()
        )
    );
    let p10 = cal.points.iter().find(|p| p.tube == 10).unwrap();
    assert_eq!(p10.status, chart::PointStatus::Excluded);
    assert!(p10.info.starts_with("#10 · 1.25 · %B "), "{}", p10.info);

    // One deviation point per standard tube (excluded ones too), 7 levels labelled by dose,
    // a reference line at 0 %.
    let bf = &c.backfit;
    assert_eq!(bf.points.len(), 14);
    let labels: Vec<&str> = bf.x_ticks.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, ["1.25", "2.5", "5", "10", "20", "40", "80"]);
    assert_eq!(bf.ref_lines.len(), 1);
    for p in &bf.points {
        assert!((0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y));
        let sp = r.points.iter().find(|s| s.tube == p.tube).unwrap();
        // Same normalisation as the 0 % line: a positive deviation lies above it.
        assert_eq!(
            p.y < bf.ref_lines[0],
            sp.delta_pct.unwrap() > 0.0,
            "tube {}",
            p.tube
        );
        assert!(p.info.contains("Δ"));
    }
    assert_eq!(
        bf.points.iter().find(|p| p.tube == 10).unwrap().status,
        chart::PointStatus::Excluded
    );

    // 4-PL: the trendline text gives the fitted parameters.
    a.settings.curve_model = beta_core::CurveModel::FourPl;
    let c4 = chart::build(&run(&a));
    assert!(c4.calibration.equation.starts_with("4-PL: A = "));
    // No curve: no equation, nothing to plot in the deviation chart.
    let empty = chart::build(&run(&beta_core::Assay::default()));
    assert!(empty.calibration.equation.is_empty() && empty.backfit.points.is_empty());
}
