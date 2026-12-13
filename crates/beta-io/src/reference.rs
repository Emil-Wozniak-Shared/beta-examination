//! Reuse of a calibration curve from another run (OPEN_QUESTIONS answer 12).
//!
//! A curve may only be reused when nothing in its calibration was changed compared with
//! the original counter file and its layout: no exclusions, no changed roles or doses
//! ("labels") and no changed cpm values.

use beta_core::{Assay, ReferenceCurve, Role, Tube, run};

use crate::error::IoError;
use crate::layout::Layout;
use crate::microbeta;
use crate::project::Project;

fn is_calib(r: Role) -> bool {
    matches!(r, Role::Total | Role::Nsb | Role::B0 | Role::Standard)
}

fn calib_tubes(a: &Assay) -> Vec<Tube> {
    a.tubes
        .iter()
        .filter(|t| is_calib(t.role))
        .cloned()
        .collect()
}

/// Check that the assay really has a usable curve.
fn check_usable(a: &Assay, name: &str) -> Result<(), IoError> {
    let r = run(a);
    if r.fit.value.is_none() {
        return Err(IoError::ReuseRefused(format!(
            "{name}: no usable standard curve in this run"
        )));
    }
    Ok(())
}

/// Curve from a raw counter file, laid out with `layout` (unchanged by definition).
pub fn from_run(text: &str, file_name: &str, layout: &Layout) -> Result<ReferenceCurve, IoError> {
    let rf = microbeta::parse(text, file_name)?;
    let mut a = rf.to_assay();
    layout.apply(&mut a);
    check_usable(&a, file_name)?;
    Ok(ReferenceCurve {
        source_name: file_name.to_string(),
        run_id: a.meta.run_id.clone(),
        tubes: calib_tubes(&a),
    })
}

/// Curve from a saved project, refused if its calibration was edited.
pub fn from_project(p: &Project, layouts: &[Layout]) -> Result<ReferenceCurve, IoError> {
    let name = &p.source_file_name;
    if p.assay.reference.is_some() {
        return Err(IoError::ReuseRefused(format!(
            "{name}: this project itself uses a curve from another run"
        )));
    }
    let layout = layouts
        .iter()
        .find(|l| l.name == p.assay.meta.layout)
        .ok_or_else(|| {
            IoError::ReuseRefused(format!(
                "{name}: layout '{}' is not available, cannot verify the curve",
                p.assay.meta.layout
            ))
        })?;
    let rf = microbeta::parse(&p.raw_file, name)?;
    let mut fresh = rf.to_assay();
    layout.apply(&mut fresh);

    let mut changes: Vec<String> = Vec::new();
    for t in &p.assay.tubes {
        let orig = fresh.tube(t.index);
        let was_calib = orig.is_some_and(|o| is_calib(o.role));
        if !is_calib(t.role) && !was_calib {
            continue;
        }
        match orig {
            None => changes.push(format!("#{}: not in the original file", t.index)),
            Some(o) => {
                if t.is_excluded() {
                    changes.push(format!("#{}: excluded", t.index));
                }
                if o.role != t.role {
                    changes.push(format!(
                        "#{}: role {} → {}",
                        t.index,
                        o.role.short(),
                        t.role.short()
                    ));
                }
                if o.dose != t.dose {
                    changes.push(format!("#{}: dose changed", t.index));
                }
                if o.cpm != t.cpm {
                    changes.push(format!("#{}: cpm changed", t.index));
                }
            }
        }
    }
    if !changes.is_empty() {
        let n = changes.len();
        changes.truncate(5);
        return Err(IoError::ReuseRefused(format!(
            "{name}: the calibration was modified ({}{})",
            changes.join("; "),
            if n > 5 {
                format!("; … {} more", n - 5)
            } else {
                String::new()
            }
        )));
    }
    check_usable(&p.assay, name)?;
    Ok(ReferenceCurve {
        source_name: name.clone(),
        run_id: p.assay.meta.run_id.clone(),
        tubes: calib_tubes(&p.assay),
    })
}
