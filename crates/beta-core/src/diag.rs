//! Diagnostics: every computed value carries the reasons why it may be questionable.
//!
//! The rule is "highlight and pass further": a failure never aborts the calculation, it
//! produces `value: None` (or a value plus a warning) and the issue travels downstream.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum IssueCode {
    /// Tube has no cpm value.
    MissingCpm,
    /// cpm ≥ B0 → %B ≥ 100: concentration below the curve (below limit of detection).
    AboveB0,
    /// cpm ≤ NSB → %B ≤ 0: concentration above the curve.
    BelowNsb,
    /// Readout outside the dose range of the standards used in the fit.
    Extrapolated,
    /// Replicate CV% above the threshold.
    HighCv,
    /// A replicate deviates from its group mean by more than the threshold.
    ReplicateOutlier,
    /// Tube excluded manually.
    Excluded,
    /// Group result computed from only some of its tubes.
    PartialGroup,
    /// A standard could not be used in the regression.
    StandardDropped,
    /// No usable standard curve.
    NoCurve,
    /// A required group (Total / NSB / B0) has no valid tubes.
    EmptyGroup,
    /// B0 − NSB ≤ 0.
    NonPositiveNet,
    /// Standard dose missing or ≤ 0.
    InvalidDose,
    /// Dilution factor ≤ 0 or not finite.
    InvalidDilution,
    /// A QC acceptance criterion failed.
    QcFail,
    /// Blank tubes differ notably from NSB.
    BlankDiffersFromNsb,
    /// Value could not be computed (division by zero, log of non-positive, …).
    NotComputable,
    /// Unknown unit or conversion impossible (molar mass missing).
    InvalidUnit,
    /// Calibration taken from another run.
    ReferenceCurve,
    /// The curve uses a model other than the workbook's log-logit least squares.
    AlternativeModel,
    /// cpm at instrument-background level: probably a cassette position without a tube.
    PossiblyEmpty,
}

impl IssueCode {
    /// Every issue code (for catalogue checks).
    pub const ALL: [IssueCode; 21] = [
        IssueCode::MissingCpm,
        IssueCode::AboveB0,
        IssueCode::BelowNsb,
        IssueCode::Extrapolated,
        IssueCode::HighCv,
        IssueCode::ReplicateOutlier,
        IssueCode::Excluded,
        IssueCode::PartialGroup,
        IssueCode::StandardDropped,
        IssueCode::NoCurve,
        IssueCode::EmptyGroup,
        IssueCode::NonPositiveNet,
        IssueCode::InvalidDose,
        IssueCode::InvalidDilution,
        IssueCode::QcFail,
        IssueCode::BlankDiffersFromNsb,
        IssueCode::NotComputable,
        IssueCode::InvalidUnit,
        IssueCode::ReferenceCurve,
        IssueCode::AlternativeModel,
        IssueCode::PossiblyEmpty,
    ];

    pub fn default_severity(self) -> Severity {
        use IssueCode::*;
        match self {
            MissingCpm | AboveB0 | BelowNsb | NoCurve | EmptyGroup | NonPositiveNet
            | InvalidDose | InvalidDilution | NotComputable | InvalidUnit => Severity::Error,
            Extrapolated | HighCv | ReplicateOutlier | PartialGroup | StandardDropped | QcFail
            | BlankDiffersFromNsb | PossiblyEmpty => Severity::Warning,
            Excluded | ReferenceCurve | AlternativeModel => Severity::Info,
        }
    }

    /// Short human-readable title in `lang`.
    pub fn title(self, lang: Lang) -> &'static str {
        lang.tr(self.title_en())
    }

    /// English text (the translation key).
    pub fn title_en(self) -> &'static str {
        match self {
            IssueCode::MissingCpm => "Missing cpm",
            IssueCode::AboveB0 => "cpm ≥ B0 (below curve, < LoD)",
            IssueCode::BelowNsb => "cpm ≤ NSB (above curve, > max)",
            IssueCode::Extrapolated => "Outside standard range (extrapolated)",
            IssueCode::HighCv => "High CV%",
            IssueCode::ReplicateOutlier => "Replicate outlier",
            IssueCode::Excluded => "Excluded",
            IssueCode::PartialGroup => "Result from incomplete replicate group",
            IssueCode::StandardDropped => "Standard dropped from fit",
            IssueCode::NoCurve => "No standard curve",
            IssueCode::EmptyGroup => "Group has no valid tubes",
            IssueCode::NonPositiveNet => "B0 − NSB ≤ 0",
            IssueCode::InvalidDose => "Invalid standard dose",
            IssueCode::InvalidDilution => "Invalid dilution",
            IssueCode::QcFail => "QC criterion failed",
            IssueCode::BlankDiffersFromNsb => "Blank tubes differ from NSB",
            IssueCode::NotComputable => "Not computable",
            IssueCode::InvalidUnit => "Invalid unit conversion",
            IssueCode::ReferenceCurve => "Calibration from another run",
            IssueCode::AlternativeModel => "Curve model differs from the workbook",
            IssueCode::PossiblyEmpty => "Possibly an empty position (no tube; set role ∅)",
        }
    }
}

pub use crate::i18n::Lang;

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Issue {
    pub code: IssueCode,
    pub severity: Severity,
    /// Free-form detail (tube number, numbers involved). Language-neutral where possible.
    pub detail: String,
}

impl Issue {
    pub fn new(code: IssueCode, detail: impl Into<String>) -> Self {
        Issue {
            code,
            severity: code.default_severity(),
            detail: detail.into(),
        }
    }

    pub fn with_severity(mut self, severity: Severity) -> Self {
        self.severity = severity;
        self
    }

    pub fn describe(&self, lang: Lang) -> String {
        if self.detail.is_empty() {
            self.code.title(lang).to_string()
        } else if self.code == IssueCode::QcFail {
            // The detail is the QC item's English name, itself a catalogue key.
            format!("{}: {}", self.code.title(lang), lang.tr(&self.detail))
        } else {
            format!("{}: {}", self.code.title(lang), self.detail)
        }
    }
}

/// A value plus the issues that affected it.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Computed<T> {
    pub value: Option<T>,
    pub issues: Vec<Issue>,
}

impl<T> Default for Computed<T> {
    fn default() -> Self {
        Computed {
            value: None,
            issues: Vec::new(),
        }
    }
}

impl<T> Computed<T> {
    pub fn ok(value: T) -> Self {
        Computed {
            value: Some(value),
            issues: Vec::new(),
        }
    }

    pub fn fail(issue: Issue) -> Self {
        Computed {
            value: None,
            issues: vec![issue],
        }
    }

    pub fn none() -> Self {
        Computed {
            value: None,
            issues: Vec::new(),
        }
    }

    pub fn with_issue(mut self, issue: Issue) -> Self {
        self.push(issue);
        self
    }

    pub fn push(&mut self, issue: Issue) {
        if !self.issues.contains(&issue) {
            self.issues.push(issue);
        }
    }

    pub fn extend_issues<'a>(&mut self, issues: impl IntoIterator<Item = &'a Issue>) {
        for i in issues {
            self.push(i.clone());
        }
    }

    /// Highest severity among issues, if any.
    pub fn severity(&self) -> Option<Severity> {
        self.issues.iter().map(|i| i.severity).max()
    }

    pub fn has(&self, code: IssueCode) -> bool {
        self.issues.iter().any(|i| i.code == code)
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Computed<U> {
        Computed {
            value: self.value.map(f),
            issues: self.issues,
        }
    }

    /// Chain a fallible step; issues of both steps are kept.
    pub fn and_then<U>(self, f: impl FnOnce(T) -> Computed<U>) -> Computed<U> {
        match self.value {
            Some(v) => {
                let mut next = f(v);
                let mut issues = self.issues;
                for i in next.issues.drain(..) {
                    if !issues.contains(&i) {
                        issues.push(i);
                    }
                }
                Computed {
                    value: next.value,
                    issues,
                }
            }
            None => Computed {
                value: None,
                issues: self.issues,
            },
        }
    }
}

impl Computed<f64> {
    /// Turn NaN / ±∞ into `None` with a [`IssueCode::NotComputable`] issue.
    pub fn finite(value: f64, what: &str) -> Self {
        if value.is_finite() {
            Computed::ok(value)
        } else {
            Computed::fail(Issue::new(IssueCode::NotComputable, what))
        }
    }
}

/// Highest severity in a slice of issues.
pub fn max_severity(issues: &[Issue]) -> Option<Severity> {
    issues.iter().map(|i| i.severity).max()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qc_failure_names_the_item_in_the_language() {
        let i = Issue::new(IssueCode::QcFail, crate::qc::QcItem::AbsR.name_en());
        assert_eq!(
            i.describe(Lang::EN),
            "QC criterion failed: |r| of regression"
        );
        assert_eq!(
            i.describe(Lang::PL),
            "Kryterium QC niespełnione: |r| regresji"
        );
        // Other details are data (tube numbers, values) and stay as they are.
        let j = Issue::new(IssueCode::HighCv, "Model");
        assert!(j.describe(Lang::PL).ends_with(": Model"));
    }

    #[test]
    fn and_then_merges_issues() {
        let a = Computed::ok(2.0).with_issue(Issue::new(IssueCode::HighCv, "a"));
        let b = a.and_then(|v| {
            Computed::ok(v * 2.0).with_issue(Issue::new(IssueCode::Extrapolated, ""))
        });
        assert_eq!(b.value, Some(4.0));
        assert_eq!(b.issues.len(), 2);
        assert_eq!(b.severity(), Some(Severity::Warning));
    }

    #[test]
    fn finite_rejects_nan() {
        assert!(Computed::finite(f64::NAN, "x").value.is_none());
        assert!(Computed::finite(f64::INFINITY, "x").has(IssueCode::NotComputable));
    }
}
