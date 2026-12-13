//! QC acceptance checks (fixes defect D14). Thresholds come from [`Settings`].

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::calc::Results;
use crate::diag::Lang;
use crate::model::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum QcItem {
    AbsR,
    NsbOverT,
    B0OverT,
    CvTotal,
    CvNsb,
    CvB0,
    ReadoutError,
}

impl QcItem {
    pub const ALL: [QcItem; 7] = [
        QcItem::AbsR,
        QcItem::NsbOverT,
        QcItem::B0OverT,
        QcItem::CvTotal,
        QcItem::CvNsb,
        QcItem::CvB0,
        QcItem::ReadoutError,
    ];

    pub fn name(self, lang: Lang) -> &'static str {
        lang.tr(self.name_en())
    }

    /// English text (the translation key).
    pub fn name_en(self) -> &'static str {
        match self {
            QcItem::AbsR => "|r| of regression",
            QcItem::NsbOverT => "NSB/T %",
            QcItem::B0OverT => "B0/T % (net)",
            QcItem::CvTotal => "c.v. % Total",
            QcItem::CvNsb => "c.v. % NSB",
            QcItem::CvB0 => "c.v. % B0",
            QcItem::ReadoutError => "Readout error %",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct QcCheck {
    pub item: QcItem,
    pub value: Option<f64>,
    /// Human-readable acceptance range, e.g. `≥ 0.98`.
    pub limit: String,
    /// `None` when the value is not available.
    pub pass: Option<bool>,
}

fn check(item: QcItem, value: Option<f64>, limit: String, ok: impl Fn(f64) -> bool) -> QcCheck {
    QcCheck {
        item,
        value,
        limit,
        pass: value.map(ok),
    }
}

pub fn evaluate(r: &Results, s: &Settings) -> Vec<QcCheck> {
    let abs_r = r.fit.value.map(|f| f.r.abs());
    vec![
        check(QcItem::AbsR, abs_r, format!("≥ {}", s.min_abs_r), |v| {
            v >= s.min_abs_r
        }),
        check(
            QcItem::NsbOverT,
            r.nsb_over_t_pct,
            format!("≤ {}", s.max_nsb_over_t_pct),
            |v| v <= s.max_nsb_over_t_pct,
        ),
        check(
            QcItem::B0OverT,
            r.b0_over_t_pct,
            format!("{} – {}", s.min_b0_over_t_pct, s.max_b0_over_t_pct),
            |v| v >= s.min_b0_over_t_pct && v <= s.max_b0_over_t_pct,
        ),
        check(
            QcItem::CvTotal,
            r.total.cv_pct,
            format!("≤ {}", s.max_cv_pct),
            |v| v <= s.max_cv_pct,
        ),
        check(
            QcItem::CvNsb,
            r.nsb.cv_pct,
            format!("≤ {}", s.max_cv_pct),
            |v| v <= s.max_cv_pct,
        ),
        check(
            QcItem::CvB0,
            r.b0.cv_pct,
            format!("≤ {}", s.max_cv_pct),
            |v| v <= s.max_cv_pct,
        ),
        check(
            QcItem::ReadoutError,
            r.backfit.readout_error_pct,
            format!("≤ {}", s.max_readout_error_pct),
            |v| v <= s.max_readout_error_pct,
        ),
    ]
}
