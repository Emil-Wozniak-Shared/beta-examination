//! Input data model: tubes, their roles, sample groups and settings.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// What a tube is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Role {
    /// Total activity (T).
    Total,
    /// Non-specific binding / background (Bg, NSB).
    Nsb,
    /// Zero standard, maximum binding (Bo, B0).
    B0,
    /// Calibration standard; dose in [`Tube::dose`].
    Standard,
    /// Unknown sample.
    #[default]
    Sample,
    /// Control / reference tube: shown, not used in calculations.
    Control,
    /// Blank tube: compared with NSB, not used otherwise.
    Blank,
    /// Ignored completely.
    Unused,
    /// Cassette position without a tube (the counter reads whole 4×6 cassettes; unfilled
    /// positions show only instrument background). Ignored completely.
    Empty,
}

impl Role {
    pub const ALL: [Role; 9] = [
        Role::Total,
        Role::Nsb,
        Role::B0,
        Role::Standard,
        Role::Sample,
        Role::Control,
        Role::Blank,
        Role::Unused,
        Role::Empty,
    ];

    pub fn index(self) -> usize {
        Role::ALL.iter().position(|r| *r == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Role {
        Role::ALL.get(i).copied().unwrap_or(Role::Unused)
    }

    /// Short label shown in tables (same in both languages, as in the workbook).
    pub fn short(self) -> &'static str {
        match self {
            Role::Total => "T",
            Role::Nsb => "NSB",
            Role::B0 => "B0",
            Role::Standard => "STD",
            Role::Sample => "S",
            Role::Control => "K",
            Role::Blank => "BL",
            Role::Unused => "—",
            Role::Empty => "∅",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        match s.trim().to_ascii_lowercase().as_str() {
            "total" | "t" => Some(Role::Total),
            "nsb" | "bg" => Some(Role::Nsb),
            "b0" | "bo" | "zero" => Some(Role::B0),
            "standard" | "std" => Some(Role::Standard),
            "sample" | "s" | "unk" => Some(Role::Sample),
            "control" | "k" | "kk" | "qc" => Some(Role::Control),
            "blank" | "bl" => Some(Role::Blank),
            "unused" | "-" => Some(Role::Unused),
            "empty" | "pusta" | "∅" => Some(Role::Empty),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Tube {
    /// Counter tube number (`Unk_n`).
    pub index: u32,
    /// Cassette well position, e.g. `A01`.
    pub position: String,
    /// Corrected counts per minute (CCPM1).
    pub cpm: Option<f64>,
    /// Counting error in % (CCPM1%).
    pub count_err_pct: Option<f64>,
    pub role: Role,
    /// Standard dose (only for [`Role::Standard`]).
    pub dose: Option<f64>,
    /// Manual exclusion with a reason (fixes spreadsheet defect D12).
    pub excluded: Option<String>,
}

impl Tube {
    pub fn is_excluded(&self) -> bool {
        self.excluded.is_some()
    }
}

/// A sample measured in one or more tubes (usually a duplicate pair).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SampleGroup {
    pub tubes: Vec<u32>,
    /// Short label, e.g. `53F` (`Mel8V09!I`).
    pub label: String,
    /// "Opis próby".
    pub description: String,
    /// "Uwagi".
    pub remarks: String,
    /// Dilution factor (per group, fixes defect D15).
    pub dilution: f64,
}

impl Default for SampleGroup {
    fn default() -> Self {
        SampleGroup {
            tubes: Vec::new(),
            label: String::new(),
            description: String::new(),
            remarks: String::new(),
            dilution: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct AssayMeta {
    /// Run id from the file name, e.g. `A16_244`.
    pub run_id: String,
    pub protocol_no: Option<u32>,
    pub protocol_name: String,
    /// Counting timestamp as ISO `YYYY-MM-DD HH:MM` when parseable, else raw text.
    pub counted_at: String,
    /// Method, e.g. `RIA`.
    pub method: String,
    /// Analyte, e.g. `Kortyzol`.
    pub analyte: String,
    /// Species / matrix, e.g. `Owce`.
    pub species: String,
    /// Assay date (free text, ISO recommended).
    pub assay_date: String,
    /// Unit of the standard doses (fixes defect D11). Default `ng/ml`.
    pub unit: String,
    /// Unit of the reported sample results; empty = same as `unit`.
    pub result_unit: String,
    /// Molar mass in g/mol, needed to convert between mass and molar units.
    pub molar_mass: Option<f64>,
    /// Name of the layout template applied.
    pub layout: String,
}

/// How replicate outliers are suggested (never excluded automatically).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum OutlierRule {
    /// No suggestions.
    Off,
    /// |Diff% from group mean| > `max_replicate_diff_pct` (works for duplicates).
    #[default]
    DiffPct,
    /// Dixon's Q test at 95 % (groups of 3–10 tubes).
    DixonQ,
}

impl OutlierRule {
    pub const ALL: [OutlierRule; 3] = [OutlierRule::Off, OutlierRule::DiffPct, OutlierRule::DixonQ];

    pub fn index(self) -> usize {
        OutlierRule::ALL
            .iter()
            .position(|r| *r == self)
            .unwrap_or(1)
    }

    pub fn from_index(i: usize) -> OutlierRule {
        OutlierRule::ALL.get(i).copied().unwrap_or_default()
    }
}

/// A calibration (T, NSB, B0, standards) taken over from another run, used by runs
/// without their own standards (e.g. samples-only continuation runs).
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct ReferenceCurve {
    /// File the curve came from.
    pub source_name: String,
    pub run_id: String,
    /// Calibration tubes with their original numbers.
    pub tubes: Vec<Tube>,
}

/// Tube numbers of reference-curve tubes are offset by this value inside results.
pub const REFERENCE_OFFSET: u32 = 1_000_000;

/// Display label of a tube number (`R9` for tube 9 of a reference curve).
pub fn tube_label(index: u32) -> String {
    if index >= REFERENCE_OFFSET {
        format!("R{}", index - REFERENCE_OFFSET)
    } else {
        index.to_string()
    }
}

/// QC thresholds and policies. Defaults from `docs/OPEN_QUESTIONS.md`.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Settings {
    /// Minimal |r| of the regression.
    pub min_abs_r: f64,
    /// Max CV% of a replicate group (T, NSB, B0, samples).
    pub max_cv_pct: f64,
    /// Max |Diff%| of a replicate from its group mean before it is flagged.
    pub max_replicate_diff_pct: f64,
    /// Max NSB/T in %.
    pub max_nsb_over_t_pct: f64,
    /// Accepted B0/T range in % (net binding (B0−NSB)/T).
    pub min_b0_over_t_pct: f64,
    pub max_b0_over_t_pct: f64,
    /// Max readout error ("Błąd odczytu", CV of recoveries) in %.
    pub max_readout_error_pct: f64,
    /// Blank mean may differ from NSB mean by at most this many % before a warning.
    pub max_blank_vs_nsb_pct: f64,
    /// Use the remaining tube(s) when some replicates of a sample are invalid.
    pub use_partial_groups: bool,
    /// How replicate outliers are suggested.
    pub outlier_rule: OutlierRule,
    /// Standard-curve model ([`crate::curve::CurveModel::LogLogit`] = workbook, default).
    pub curve_model: crate::curve::CurveModel,
    /// Trailing positions of the last cassette below this cpm (and below the NSB mean)
    /// are marked [`Role::Empty`] when a layout is applied.
    pub empty_max_cpm: f64,
}

impl Settings {
    /// cpm below which a tube is treated as an empty position: [`Settings::empty_max_cpm`],
    /// capped by the NSB mean (a tube with tracer never counts below NSB). `None` = off.
    pub fn empty_limit(&self, nsb_mean: Option<f64>) -> Option<f64> {
        let mut limit = self.empty_max_cpm;
        if let Some(n) = nsb_mean.filter(|n| n.is_finite()) {
            limit = limit.min(n);
        }
        (limit.is_finite() && limit > 0.0).then_some(limit)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            min_abs_r: 0.98,
            max_cv_pct: 15.0,
            max_replicate_diff_pct: 20.0,
            max_nsb_over_t_pct: 5.0,
            min_b0_over_t_pct: 15.0,
            max_b0_over_t_pct: 60.0,
            max_readout_error_pct: 20.0,
            max_blank_vs_nsb_pct: 50.0,
            use_partial_groups: true,
            outlier_rule: OutlierRule::DiffPct,
            empty_max_cpm: 50.0,
            curve_model: crate::curve::CurveModel::LogLogit,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Assay {
    pub meta: AssayMeta,
    pub tubes: Vec<Tube>,
    pub samples: Vec<SampleGroup>,
    pub settings: Settings,
    /// Calibration from another run (replaces this run's own T/NSB/B0/standards).
    pub reference: Option<ReferenceCurve>,
}

impl Assay {
    pub fn tube(&self, index: u32) -> Option<&Tube> {
        self.tubes.iter().find(|t| t.index == index)
    }

    pub fn tube_mut(&mut self, index: u32) -> Option<&mut Tube> {
        self.tubes.iter_mut().find(|t| t.index == index)
    }

    /// Mark unfilled cassette positions at the end of the run as [`Role::Empty`].
    ///
    /// The counter reads whole cassettes (e.g. 4×6), so positions after the last real tube
    /// are counted too and show only instrument background (an entirely empty cassette
    /// may be counted as well). Walking back from the last tube, every [`Role::Sample`]
    /// tube below [`Settings::empty_limit`] is marked empty; the first tube that does not
    /// qualify stops the walk. Low tubes inside the run are left to the user (they get
    /// [`crate::IssueCode::PossiblyEmpty`]). Returns the number of tubes marked.
    /// The caller should regroup samples afterwards.
    pub fn mark_empty_tail(&mut self) -> usize {
        let nsb: Vec<f64> = self
            .tubes
            .iter()
            .filter(|t| t.role == Role::Nsb && !t.is_excluded())
            .filter_map(|t| t.cpm)
            .filter(|c| c.is_finite())
            .collect();
        let nsb_mean = (!nsb.is_empty()).then(|| nsb.iter().sum::<f64>() / nsb.len() as f64);
        let Some(limit) = self.settings.empty_limit(nsb_mean) else {
            return 0;
        };
        let mut marked = 0;
        for t in self.tubes.iter_mut().rev() {
            match t.cpm {
                Some(c) if t.role == Role::Sample && c < limit => {
                    t.role = Role::Empty;
                    t.dose = None;
                    marked += 1;
                }
                _ => break,
            }
        }
        marked
    }

    /// Run the empty-position detection again (e.g. after the limit changed): the empty
    /// block at the end is turned back into samples first, then detected anew. Empty
    /// positions set by hand inside the run are kept. The caller should regroup samples.
    pub fn redetect_empty_tail(&mut self) -> usize {
        for t in self.tubes.iter_mut().rev() {
            if t.role != Role::Empty {
                break;
            }
            t.role = Role::Sample;
        }
        self.mark_empty_tail()
    }

    /// Rebuild sample groups from tubes with [`Role::Sample`], `replicates` consecutive tubes
    /// per group. Labels/descriptions/dilutions of groups whose first tube is unchanged are kept.
    pub fn regroup_samples(&mut self, replicates: usize) {
        let replicates = replicates.max(1);
        let old = std::mem::take(&mut self.samples);
        let sample_tubes: Vec<u32> = self
            .tubes
            .iter()
            .filter(|t| t.role == Role::Sample)
            .map(|t| t.index)
            .collect();
        let mut groups: Vec<SampleGroup> = Vec::new();
        let mut current: Vec<u32> = Vec::new();
        for idx in sample_tubes {
            // A gap in numbering starts a new group.
            if let Some(&last) = current.last()
                && (idx != last + 1 || current.len() >= replicates)
            {
                groups.push(SampleGroup {
                    tubes: std::mem::take(&mut current),
                    ..Default::default()
                });
            }
            current.push(idx);
        }
        if !current.is_empty() {
            groups.push(SampleGroup {
                tubes: current,
                ..Default::default()
            });
        }
        for g in &mut groups {
            if let Some(prev) = old.iter().find(|o| o.tubes.first() == g.tubes.first()) {
                g.label = prev.label.clone();
                g.description = prev.description.clone();
                g.remarks = prev.remarks.clone();
                g.dilution = prev.dilution;
            }
        }
        self.samples = groups;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tube(i: u32, role: Role) -> Tube {
        Tube {
            index: i,
            role,
            cpm: Some(1.0),
            ..Default::default()
        }
    }

    #[test]
    fn regroup_pairs_with_gap() {
        let mut a = Assay {
            tubes: vec![
                tube(1, Role::Sample),
                tube(2, Role::Sample),
                tube(3, Role::Sample),
                tube(4, Role::Control),
                tube(5, Role::Sample),
                tube(6, Role::Sample),
            ],
            ..Default::default()
        };
        a.samples = vec![SampleGroup {
            tubes: vec![1, 2],
            label: "X".into(),
            ..Default::default()
        }];
        a.regroup_samples(2);
        let t: Vec<Vec<u32>> = a.samples.iter().map(|g| g.tubes.clone()).collect();
        assert_eq!(t, vec![vec![1, 2], vec![3], vec![5, 6]]);
        assert_eq!(a.samples[0].label, "X");
    }

    fn plate(cpm: &[f64], nsb: usize) -> Assay {
        const POS: [&str; 4] = ["A01", "A02", "A03", "A04"];
        Assay {
            tubes: cpm
                .iter()
                .enumerate()
                .map(|(i, c)| Tube {
                    index: i as u32 + 1,
                    position: POS[i % 4].into(),
                    cpm: Some(*c),
                    role: if i < nsb { Role::Nsb } else { Role::Sample },
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn empty_tail_stops_at_first_real_tube() {
        // NSB mean 40; positions 7–8 are empty; tube 4 is low but inside the run.
        let mut a = plate(&[40.0, 40.0, 300.0, 10.0, 290.0, 280.0, 18.0, 17.0], 2);
        assert_eq!(a.mark_empty_tail(), 2);
        let roles: Vec<Role> = a.tubes.iter().map(|t| t.role).collect();
        assert_eq!(roles[6..], [Role::Empty, Role::Empty]);
        assert_eq!(roles[3], Role::Sample);
        // A whole empty cassette at the end: the walk crosses cassettes, never NSB.
        let mut a = plate(&[40.0, 40.0, 300.0, 20.0, 10.0, 10.0, 10.0, 10.0], 2);
        assert_eq!(a.mark_empty_tail(), 5);
        assert_eq!(a.tubes[2].role, Role::Sample);
        assert_eq!(a.tubes[1].role, Role::Nsb);
    }

    #[test]
    fn redetect_follows_the_limit() {
        let mut a = plate(&[300.0, 300.0, 40.0, 30.0, 20.0, 10.0], 0);
        assert_eq!(a.mark_empty_tail(), 4);
        a.settings.empty_max_cpm = 25.0;
        assert_eq!(a.redetect_empty_tail(), 2);
        assert_eq!(a.tubes[3].role, Role::Sample);
        assert_eq!(a.tubes[4].role, Role::Empty);
        a.settings.empty_max_cpm = 0.0;
        assert_eq!(a.redetect_empty_tail(), 0);
        assert!(a.tubes.iter().all(|t| t.role == Role::Sample));
    }

    #[test]
    fn empty_tail_capped_by_nsb_and_setting() {
        // Below 50 cpm but not below the NSB mean (30): kept as a sample.
        let mut a = plate(&[30.0, 30.0, 300.0, 35.0], 2);
        assert_eq!(a.mark_empty_tail(), 0);
        // No NSB: the setting alone decides.
        let mut a = plate(&[300.0, 300.0, 49.0, 51.0], 0);
        assert_eq!(a.mark_empty_tail(), 0);
        let mut a = plate(&[300.0, 300.0, 51.0, 49.0], 0);
        assert_eq!(a.mark_empty_tail(), 1);
        // A limit of 0 disables the detection.
        let mut b = plate(&[300.0, 300.0, 51.0, 1.0], 0);
        b.settings.empty_max_cpm = 0.0;
        assert_eq!(b.mark_empty_tail(), 0);
    }

    #[test]
    fn role_roundtrip() {
        for r in Role::ALL {
            assert_eq!(Role::from_index(r.index()), r);
        }
        assert_eq!(Role::parse("Bg"), Some(Role::Nsb));
        assert_eq!(Role::parse("Bo"), Some(Role::B0));
        // The GUI colours (widgets.slint RoleColors) rely on this order.
        assert_eq!(Role::Empty.index(), 8);
    }
}
