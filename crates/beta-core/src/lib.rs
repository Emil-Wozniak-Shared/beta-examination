//! Pure calculation engine reproducing (and fixing) the `A16_244.xlsx` RIA workbook.
//!
//! See `docs/SPREADSHEET_SPEC.md` for the formulas. Nothing in this crate panics on any
//! input: invalid values become [`Computed`] with `value: None` and a list of [`Issue`]s.

pub mod calc;
pub mod curve;
pub mod diag;
pub mod i18n;
pub mod model;
pub mod qc;
pub mod stats;
pub mod trend;
pub mod units;

pub use calc::{Results, run};
pub use curve::CurveModel;
pub use diag::{Computed, Issue, IssueCode, Lang, Severity};
pub use model::{
    Assay, AssayMeta, OutlierRule, ReferenceCurve, Role, SampleGroup, Settings, Tube, tube_label,
};
