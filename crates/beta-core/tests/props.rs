//! Property tests: no input may panic; readout inverts the curve.

use beta_core::curve::{CalPoint, CurveModel, Fit, fit, fit_model, logit, pct_b};
use beta_core::trend::{self, Target, levey_jennings};
use beta_core::{Assay, Role, SampleGroup, Tube, run};
use proptest::prelude::*;

fn any_cpm() -> impl Strategy<Value = Option<f64>> {
    prop_oneof![
        Just(None),
        Just(Some(f64::NAN)),
        Just(Some(f64::INFINITY)),
        Just(Some(0.0)),
        (-1e6f64..1e7).prop_map(Some),
    ]
}

fn any_tube(i: u32) -> impl Strategy<Value = Tube> {
    (
        any_cpm(),
        0usize..Role::ALL.len(),
        prop::option::of(-10f64..200.0),
        any::<bool>(),
    )
        .prop_map(move |(cpm, role, dose, ex)| Tube {
            index: i,
            cpm,
            role: Role::from_index(role),
            dose,
            excluded: ex.then(|| "x".to_string()),
            ..Default::default()
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn run_never_panics(
        tubes in (1usize..60).prop_flat_map(|n| {
            (1..=n as u32).map(any_tube).collect::<Vec<_>>()
        }),
        dil in prop_oneof![Just(0.0), Just(-1.0), Just(f64::NAN), 0.1f64..100.0],
        model in 0usize..CurveModel::ALL.len(),
    ) {
        let mut a = Assay { tubes, ..Default::default() };
        a.settings.curve_model = CurveModel::from_index(model);
        a.regroup_samples(2);
        a.samples.push(SampleGroup { tubes: vec![999], dilution: dil, ..Default::default() });
        for g in &mut a.samples { g.dilution = dil; }
        let r = run(&a);
        // QC history metrics of any run are finite.
        prop_assert!(trend::metrics(&r).iter().all(|(_, v)| v.is_finite()));
        prop_assert_eq!(r.tubes.len(), a.tubes.len());
        prop_assert_eq!(r.samples.len(), a.samples.len());
        for s in &r.samples {
            if let Some(v) = s.mean.value { prop_assert!(v.is_finite()); }
        }
    }

    #[test]
    fn readout_inverts_curve(a in -2f64..2.0, b in -3f64..-0.2, dose in 0.01f64..1000.0) {
        let f = Fit {
            a, b, r: -1.0, sd_a: 0.0, sd_b: 0.0, n: 5, dose_min: 0.001, dose_max: 1e4,
            model: CurveModel::LogLogit, four_pl: None,
        };
        let y = a + b * dose.log10();
        let pct = 100.0 * 10f64.powf(y) / (1.0 + 10f64.powf(y));
        prop_assume!(pct > 1e-6 && pct < 100.0 - 1e-6);
        let (nsb, net) = (30.0, 400.0);
        let cpm = nsb + pct * net / 100.0;
        let back = f.readout(cpm, nsb, net).value.unwrap();
        prop_assert!((back - dose).abs() <= 1e-6 * dose.max(1.0), "{back} vs {dose}");
        prop_assert!(pct_b(cpm, nsb, net).value.is_some());
        prop_assert!(logit(pct).value.is_some());
    }

    #[test]
    fn levey_jennings_never_panics(
        values in prop::collection::vec(prop_oneof![
            Just(None),
            Just(Some(f64::NAN)),
            Just(Some(f64::INFINITY)),
            Just(Some(f64::MAX)),
            Just(Some(-f64::MAX)),
            (-1e6f64..1e6).prop_map(Some),
        ], 0..40),
        baseline in 0usize..50,
        mean in prop_oneof![Just(f64::NAN), -1e3f64..1e3],
        sd in prop_oneof![Just(0.0), Just(-1.0), Just(f64::INFINITY), 1e-9f64..1e3],
    ) {
        for target in [Target::Baseline(baseline), Target::Fixed { mean, sd }] {
            let lj = levey_jennings(&values, target);
            prop_assert_eq!(lj.points.len(), values.len());
            for p in &lj.points {
                if let Some(z) = p.z { prop_assert!(z.is_finite()); }
                if p.value.is_none() { prop_assert!(p.rules.is_empty()); }
            }
            if let Some(sd) = lj.sd { prop_assert!(sd > 0.0 && sd.is_finite()); }
        }
    }

    #[test]
    fn fit_never_panics(pts in prop::collection::vec((-5f64..5.0, -5f64..5.0), 0..20)) {
        let _ = fit(&pts);
    }

    #[test]
    fn every_model_never_panics(
        pts in prop::collection::vec((-1f64..200.0, -100f64..1e5, -20f64..120.0), 0..24),
        model in 0usize..CurveModel::ALL.len(),
    ) {
        let cal: Vec<CalPoint> = pts.iter().map(|&(dose, cpm, pct)| CalPoint { dose, cpm, pct }).collect();
        let (b0, std): (Vec<CalPoint>, Vec<CalPoint>) = cal.into_iter().partition(|p| p.dose < 0.5);
        let b0: Vec<CalPoint> = b0.into_iter().map(|p| CalPoint { dose: 0.0, ..p }).collect();
        let f = fit_model(CurveModel::from_index(model), &std, &b0);
        if let Some(f) = f.value {
            for pct in [-5.0, 0.0, 1.0, 50.0, 99.0, 100.0, f64::NAN] {
                if let Some(d) = f.dose_at_pct(pct).value { prop_assert!(d.is_finite()); }
            }
            for x in [-3.0, 0.0, 2.0] { let _ = f.logit_at(x); }
        }
    }
}
