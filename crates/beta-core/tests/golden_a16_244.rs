//! Golden test: reproduce the cached values of `docs/A16_244.xlsx` (sheet Mel8V09).
//! Cells affected by spreadsheet defects assert the *corrected* value.

use beta_core::calc::OutOfRange;
use beta_core::{Assay, IssueCode, Role, Tube, run};

const T: &[(u32, f64)] = &[(1, 1976.0), (2, 1982.0)];
const NSB: &[(u32, f64)] = &[(3, 49.0), (4, 32.0), (5, 36.0)];
const B0: &[(u32, f64)] = &[(6, 458.0), (7, 459.0), (8, 447.0)];
const STD: &[(u32, f64, f64)] = &[
    (9, 1.25, 412.0),
    (10, 1.25, 390.0),
    (11, 2.5, 378.0),
    (12, 2.5, 352.0),
    (13, 5.0, 322.0),
    (14, 5.0, 316.0),
    (15, 10.0, 225.0),
    (16, 10.0, 249.0),
    (17, 20.0, 165.0),
    (18, 20.0, 174.0),
    (19, 40.0, 102.0),
    (20, 40.0, 116.0),
    (21, 80.0, 74.0),
    (22, 80.0, 65.0),
];
const SAMPLES: &[(u32, f64)] = &[
    (25, 219.0),
    (26, 224.0),
    (27, 164.0),
    (28, 191.0),
    (39, 293.0),
    (40, 330.0),
    (371, 438.0),
    (372, 537.0),
];

fn tube(index: u32, cpm: f64, role: Role) -> Tube {
    Tube {
        index,
        cpm: Some(cpm),
        role,
        ..Default::default()
    }
}

fn assay(exclude_tube_3: bool) -> Assay {
    let mut tubes = Vec::new();
    tubes.extend(T.iter().map(|&(i, c)| tube(i, c, Role::Total)));
    tubes.extend(NSB.iter().map(|&(i, c)| tube(i, c, Role::Nsb)));
    tubes.extend(B0.iter().map(|&(i, c)| tube(i, c, Role::B0)));
    tubes.extend(STD.iter().map(|&(i, d, c)| Tube {
        dose: Some(d),
        ..tube(i, c, Role::Standard)
    }));
    tubes.push(tube(23, 512.0, Role::Control));
    tubes.push(tube(24, 536.0, Role::Control));
    tubes.extend(SAMPLES.iter().map(|&(i, c)| tube(i, c, Role::Sample)));
    if exclude_tube_3 {
        tubes[2].excluded = Some("outlier (removed in workbook)".into());
    }
    let mut a = Assay {
        tubes,
        ..Default::default()
    };
    a.regroup_samples(2);
    a
}

#[track_caller]
fn close(actual: Option<f64>, expected: f64) {
    let a = actual.unwrap_or_else(|| panic!("expected {expected}, got None"));
    let tol = 1e-9 * expected.abs().max(1.0);
    assert!((a - expected).abs() <= tol, "expected {expected}, got {a}");
}

#[test]
fn control_groups() {
    let r = run(&assay(true));
    close(r.total.mean.value, 1979.0); // F5
    close(r.total.cv_pct, 0.214383056448675); // F7
    close(r.total.diffs[0].1, -0.15159171298636); // F8
    close(r.total.pct_t, 100.0); // F4
    close(r.nsb.mean.value, 34.0); // G5 / I16
    assert_eq!(r.nsb.n, 2); // G6
    close(r.nsb.cv_pct, 8.31890330807703); // G7
    close(r.nsb.pct_b0, 8.0824088748019); // G3
    close(r.nsb.pct_t, 1.71803941384538); // G4
    close(r.b0.mean.value, 454.666666666667); // H5
    assert_eq!(r.b0.n, 3); // H6
    close(r.b0.cv_pct, 1.46444166828726); // H7
    close(r.b0.pct_b0, 100.0); // H3
    close(r.b0.pct_t, 21.2565268654203); // H4
    close(r.b0.diffs[0].1, 0.733137829912025); // H8
    close(r.b0.diffs[1].1, 0.953079178885631); // H9
    close(r.net.value, 420.666666666667); // J18
    close(r.b0_over_t_pct, 21.2565268654202); // P3
    close(r.nsb_over_t_pct, 1.71803941384538); // P6
}

#[test]
fn standard_groups() {
    let r = run(&assay(true));
    assert_eq!(r.standards.len(), 7);
    let s1 = &r.standards[0];
    close(s1.mean.value, 401.0); // I5
    close(s1.pct_b0, 87.2424722662441); // I3
    close(s1.pct_t, 18.544719555331); // I4
    close(s1.cv_pct, 3.87938882446485); // I7
    close(s1.diffs[0].1, 2.7431421446384); // I8
    // O8/O9 are wrong in the workbook (divide by the 40 ng/ml mean, defect D1).
    let s80 = &r.standards[6];
    close(s80.diffs[0].1, 74.0 * 100.0 / 69.5 - 100.0);
    close(s80.diffs[1].1, 65.0 * 100.0 / 69.5 - 100.0);
}

#[test]
fn regression() {
    let r = run(&assay(true));
    let f = r.fit.value.expect("fit");
    assert_eq!(f.n, 14); // N18
    close(Some(f.b), -1.04030283575261); // N19
    close(Some(f.a), 0.994582780885827); // N20
    close(Some(f.r), -0.993442394368955); // N21
    close(Some(f.sd_b), 0.0345621668664497); // O19
    close(Some(f.sd_a), 0.0403427436187498); // O20

    let p = &r.points[0];
    close(p.pct_b.value, 89.8573692551505); // H23
    close(p.log_dose, 0.0969100130080564); // I23
    close(p.logit.value, 0.947403084909016); // J23
    close(p.backfit.value, 1.11007388641754); // O25
    close(p.delta_pct, -11.1940890865969); // R25
    close(p.ratio, 0.888059109134031); // S25
    close(r.points[13].backfit.value, 102.989529663225); // O38

    close(r.backfit.level_cv[0].1, 31.7879445261223); // Q25
    close(r.backfit.level_cv[6].1, 18.8017018166426); // Q37
    close(r.backfit.mean_cv, 16.7874860632872); // Q45
    close(r.backfit.sd_cv, 9.60985383602968); // Q46
    close(r.backfit.mean_ratio, 1.01335597296815); // R45
    close(r.backfit.sd_ratio, 0.178669323961918); // R46
    close(r.backfit.readout_error_pct, 17.6314472631558); // R47

    close(r.ed[0].dose.value, 2.38405290804622); // N45 B80
    close(r.ed[1].dose.value, 9.03756026172973); // N46 B50
    close(r.ed[2].dose.value, 34.259934084824); // N47 B20
}

#[test]
fn samples() {
    let r = run(&assay(true));
    close(r.tube(25).unwrap().readout.value, 11.4052520377423); // C44
    close(r.tube(26).unwrap().readout.value, 10.8897824808418); // C45
    let p1 = &r.samples[0];
    close(p1.mean.value, 11.147517259292); // F44
    close(p1.cv_pct, 3.26971477775372); // G44
    assert!(p1.mean.issues.is_empty(), "{:?}", p1.mean.issues);
    close(r.samples[1].mean.value, 17.2313915060697); // F46

    // (39,40): F58/G58 – c.v. above 15 % → HighCv warning.
    let p = &r.samples[2];
    close(p.mean.value, 4.84059290214398);
    close(p.cv_pct, 26.4273257463334);
    assert!(p.mean.has(IssueCode::HighCv));

    // (371,372): workbook shows #VALUE! (defect D5). We keep 371 and flag the pair.
    let p = &r.samples[3];
    close(r.tube(371).unwrap().readout.value, 0.421849351399325); // C390
    assert!(
        r.tube(372)
            .unwrap()
            .issues
            .iter()
            .any(|i| i.code == IssueCode::AboveB0)
    );
    close(p.mean.value, 0.421849351399325);
    assert!(p.mean.has(IssueCode::PartialGroup));
    assert!(p.mean.has(IssueCode::Extrapolated)); // 0.42 < 1.25 ng/ml
    // Shown as "< 1.25 (0.422)": marker plus number (OPEN_QUESTIONS answer 5).
    assert_eq!(p.out_of_range, Some(OutOfRange::BelowCurve));
    close(p.limit, 1.25);
}

#[test]
fn dilution_is_per_group() {
    let mut a = assay(true);
    a.samples[0].dilution = 2.0;
    let r = run(&a);
    close(r.samples[0].mean.value, 2.0 * 11.147517259292);
    close(r.samples[1].mean.value, 17.2313915060697); // unaffected (defect D15)
}

#[test]
fn outlier_is_flagged_when_not_excluded() {
    let r = run(&assay(false));
    let t3 = r.tube(3).unwrap();
    assert!(
        t3.issues
            .iter()
            .any(|i| i.code == IssueCode::ReplicateOutlier)
    );
    assert!(r.fit.value.is_some());
}

#[test]
fn whole_pair_above_b0() {
    let mut a = assay(true);
    for t in a
        .tubes
        .iter_mut()
        .filter(|t| t.index == 25 || t.index == 26)
    {
        t.cpm = Some(600.0);
    }
    let r = run(&a);
    assert_eq!(r.samples[0].mean.value, None);
    assert_eq!(r.samples[0].out_of_range, Some(OutOfRange::BelowCurve));
    // The rest of the run is unaffected.
    close(r.samples[1].mean.value, 17.2313915060697);
}

#[test]
fn broken_standard_is_dropped_not_fatal() {
    let mut a = assay(true);
    a.tubes.iter_mut().find(|t| t.index == 9).unwrap().cpm = Some(5000.0); // %B > 100
    let r = run(&a);
    let f = r.fit.value.expect("fit still computed");
    assert_eq!(f.n, 13);
    assert!(
        r.tube(9)
            .unwrap()
            .issues
            .iter()
            .any(|i| i.code == IssueCode::StandardDropped)
    );
}

#[test]
fn missing_nsb_gives_no_curve_but_results_exist() {
    let mut a = assay(true);
    for t in a.tubes.iter_mut().filter(|t| t.role == Role::Nsb) {
        t.role = Role::Unused;
    }
    let r = run(&a);
    assert!(r.fit.value.is_none());
    assert!(r.issues.iter().any(|i| i.code == IssueCode::EmptyGroup));
    assert_eq!(r.samples.len(), 4);
    assert!(r.samples.iter().all(|s| s.mean.value.is_none()));
}

#[test]
fn qc_passes_for_reference_run() {
    let r = run(&assay(true));
    assert!(r.qc.iter().all(|c| c.pass == Some(true)), "{:?}", r.qc);
}

#[test]
fn dixon_rule_and_off_rule() {
    use beta_core::OutlierRule;
    let mut a = assay(false);
    // NSB 49/32/36: Q = 13/17 = 0.765 < 0.970 → no suggestion at 95 %.
    a.settings.outlier_rule = OutlierRule::DixonQ;
    let r = run(&a);
    assert!(
        !r.tube(3)
            .unwrap()
            .issues
            .iter()
            .any(|i| i.code == IssueCode::ReplicateOutlier)
    );
    // A clear outlier is suggested.
    a.tube_mut(3).unwrap().cpm = Some(400.0);
    let r = run(&a);
    assert!(
        r.tube(3)
            .unwrap()
            .issues
            .iter()
            .any(|i| i.code == IssueCode::ReplicateOutlier)
    );
    a.settings.outlier_rule = OutlierRule::Off;
    let r = run(&a);
    assert!(
        !r.tube(3)
            .unwrap()
            .issues
            .iter()
            .any(|i| i.code == IssueCode::ReplicateOutlier)
    );
}

#[test]
fn result_unit_conversion() {
    let mut a = assay(true);
    a.meta.unit = "ng/ml".into();
    a.meta.result_unit = "nmol/l".into();
    let r = run(&a);
    assert!(r.samples[0].mean.has(IssueCode::InvalidUnit));
    assert!(r.issues.iter().any(|i| i.code == IssueCode::InvalidUnit));
    a.meta.molar_mass = Some(362.46); // cortisol
    let r = run(&a);
    close(
        r.samples[0].mean.value,
        11.147517259292 * 1e-6 / 362.46 / 1e-9,
    );
    a.meta.result_unit = "pg/ml".into();
    let r = run(&a);
    close(r.samples[0].mean.value, 11147.517259292);
    // ED points stay in the standards unit.
    close(r.ed[1].dose.value, 9.03756026172973);
}

#[test]
fn range_markers_carry_the_limit() {
    let mut a = assay(true);
    a.samples[3].dilution = 2.0; // pair (371, 372): 0.4218 × 2, below 1.25 × 2
    let r = run(&a);
    let p = &r.samples[3];
    assert_eq!(p.out_of_range, Some(OutOfRange::BelowCurve));
    close(p.limit, 2.5);
    close(p.mean.value, 2.0 * 0.421849351399325);
    for t in a
        .tubes
        .iter_mut()
        .filter(|t| t.index == 25 || t.index == 26)
    {
        t.cpm = Some(20.0); // ≤ NSB → above the curve
    }
    let r = run(&a);
    assert_eq!(r.samples[0].out_of_range, Some(OutOfRange::AboveCurve));
    close(r.samples[0].limit, 80.0);
}

#[test]
fn reference_curve_replaces_own_calibration() {
    use beta_core::ReferenceCurve;
    let full = assay(true);
    // A samples-only run: the same sample tubes, no calibration of its own.
    let mut samples_only = Assay {
        tubes: full
            .tubes
            .iter()
            .filter(|t| t.role == Role::Sample)
            .cloned()
            .collect(),
        ..Default::default()
    };
    samples_only.regroup_samples(2);
    let r = run(&samples_only);
    assert!(r.fit.value.is_none());
    samples_only.reference = Some(ReferenceCurve {
        source_name: "A16_244.txt".into(),
        run_id: "A16_244".into(),
        tubes: full
            .tubes
            .iter()
            .filter(|t| t.role != Role::Sample && t.role != Role::Control)
            .cloned()
            .collect(),
    });
    let r = run(&samples_only);
    let f = r.fit.value.expect("fit from reference");
    close(Some(f.b), -1.04030283575261);
    close(r.samples[0].mean.value, 11.147517259292);
    assert!(r.issues.iter().any(|i| i.code == IssueCode::ReferenceCurve));
    assert_eq!(beta_core::tube_label(r.points[0].tube), "R9");
}

/// Alternative curve models (SPREADSHEET_SPEC §9) cross-checked against the independent
/// pure-Python implementation in `docs/fit-study/fit_study.py` (fits 4-PL in cpm space,
/// the app in %B space; the two are equivalent). ED50 = dose at %B 50.
#[test]
fn alternative_models_match_fit_study() {
    use beta_core::CurveModel;
    // (exclude tube 3, model, ED50, readout error %)
    let cases = [
        (
            false,
            CurveModel::LogLogit,
            8.66658533167435,
            19.0973717201713,
        ),
        (
            false,
            CurveModel::LogLogitWeighted,
            9.04602624672153,
            19.207219414023704,
        ),
        (
            false,
            CurveModel::FourPl,
            9.476274191740265,
            15.604707946687759,
        ),
        (
            false,
            CurveModel::FourPlWeighted,
            9.355767118741756,
            15.784640384840209,
        ),
        (
            true,
            CurveModel::LogLogitWeighted,
            9.316908677363587,
            17.632729500676408,
        ),
        (
            true,
            CurveModel::FourPl,
            9.702721087032412,
            15.604707946687759,
        ),
        (
            true,
            CurveModel::FourPlWeighted,
            9.576863709237843,
            15.784640384840209,
        ),
    ];
    for (excl, model, ed50, readout) in cases {
        let mut a = assay(excl);
        a.settings.curve_model = model;
        let r = run(&a);
        let fit = r
            .fit
            .value
            .unwrap_or_else(|| panic!("{model:?}: {:?}", r.fit.issues));
        assert_eq!(fit.model, model);
        let e =
            r.ed.iter()
                .find(|e| e.pct == 50.0)
                .unwrap()
                .dose
                .value
                .unwrap();
        let ro = r.backfit.readout_error_pct.unwrap();
        assert!(
            (e / ed50 - 1.0).abs() < 1e-5,
            "{model:?} excl={excl}: ED50 {e} vs {ed50}"
        );
        assert!(
            (ro / readout - 1.0).abs() < 1e-5,
            "{model:?}: readout {ro} vs {readout}"
        );
        if model.is_four_pl() {
            // EC50 does not depend on the response scale (cpm or %B).
            let c = fit.four_pl.unwrap().ec50;
            let want = 10f64.powf(if model == CurveModel::FourPl {
                1.0327085881472382
            } else {
                1.0196601674891388
            });
            assert!(
                (c / want - 1.0).abs() < 1e-5,
                "{model:?}: EC50 {c} vs {want}"
            );
        }
        // A non-workbook model is always visible; the default never shows a notice.
        assert_eq!(
            r.issues
                .iter()
                .any(|i| i.code == IssueCode::AlternativeModel),
            model != CurveModel::LogLogit
        );
    }
}
