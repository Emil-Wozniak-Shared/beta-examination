//! Plate layout templates (TOML): assign roles and doses to tubes in counter order.
//!
//! ```toml
//! name = "Kortyzol 24×16"
//! unit = "ng/ml"
//! sample_replicates = 2
//! detect_empty = true
//! [[block]]
//! role = "total"
//! count = 2
//! [[block]]
//! role = "standard"
//! doses = [1.25, 2.5, 5, 10, 20, 40, 80]
//! replicates = 2
//! ```
//! Blocks are laid out from the first tube; every remaining tube is a sample, except the
//! last `trailing_blanks` tubes, which get `trailing_role` (default `blank`). With
//! `detect_empty` (default on), unfilled positions at the end of the last cassette are
//! then marked empty (see [`beta_core::Assay::mark_empty_tail`]).

use serde::{Deserialize, Serialize};

use beta_core::{Assay, Role};

use crate::error::IoError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub role: String,
    /// Number of tubes (non-standard blocks).
    #[serde(default)]
    pub count: Option<usize>,
    /// Standard doses, one per level.
    #[serde(default)]
    pub doses: Vec<f64>,
    /// Replicates per standard level.
    #[serde(default)]
    pub replicates: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub analyte: String,
    #[serde(default)]
    pub species: String,
    #[serde(default = "default_unit")]
    pub unit: String,
    #[serde(default = "two")]
    pub sample_replicates: usize,
    #[serde(default)]
    pub trailing_blanks: usize,
    /// Role of the trailing tubes (`blank` or `unused`).
    #[serde(default = "blank")]
    pub trailing_role: String,
    /// Mark unfilled positions of the last cassette as empty (by cpm).
    #[serde(default = "yes")]
    pub detect_empty: bool,
    #[serde(default, rename = "block")]
    pub blocks: Vec<Block>,
}

fn default_unit() -> String {
    "ng/ml".into()
}
fn two() -> usize {
    2
}
fn yes() -> bool {
    true
}
fn blank() -> String {
    "blank".into()
}

pub const KORTYZOL: &str = include_str!("../templates/kortyzol-24x16.toml");
pub const SAMPLES_ONLY: &str = include_str!("../templates/samples-only.toml");
pub const PROFILE_1: &str = include_str!("../templates/profile-1.toml");
pub const PROFILE_2: &str = include_str!("../templates/profile-2.toml");

/// Templates shipped with the application (the first one is the default).
pub fn builtin() -> Vec<Layout> {
    [KORTYZOL, PROFILE_1, PROFILE_2, SAMPLES_ONLY]
        .iter()
        .filter_map(|s| Layout::from_toml(s).ok())
        .collect()
}

/// The editable form of a layout ("profile"): blocks in the fixed order
/// T → NSB → B0 → standards → unused, then samples to the end.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub name: String,
    pub total: usize,
    pub nsb: usize,
    pub b0: usize,
    pub doses: Vec<f64>,
    pub std_replicates: usize,
    /// Unused tubes after the standards (e.g. 23–24 in the Kortyzol layout).
    pub unused: usize,
    pub sample_replicates: usize,
}

impl Layout {
    /// The layout as a [`Profile`], or `None` when its blocks do not follow the fixed order
    /// (such layouts can only be edited as TOML).
    pub fn to_profile(&self) -> Option<Profile> {
        const ORDER: [Role; 5] = [
            Role::Total,
            Role::Nsb,
            Role::B0,
            Role::Standard,
            Role::Unused,
        ];
        let mut p = Profile {
            name: self.name.clone(),
            total: 0,
            nsb: 0,
            b0: 0,
            doses: Vec::new(),
            std_replicates: 2,
            unused: 0,
            sample_replicates: self.sample_replicates,
        };
        if self.trailing_blanks > 0 {
            return None;
        }
        let mut next = 0;
        for b in &self.blocks {
            let role = Role::parse(&b.role)?;
            let pos = ORDER.iter().position(|r| *r == role)?;
            if pos < next {
                return None;
            }
            next = pos + 1;
            let n = b.count.unwrap_or(1);
            match role {
                Role::Total => p.total = n,
                Role::Nsb => p.nsb = n,
                Role::B0 => p.b0 = n,
                Role::Standard => {
                    p.doses = b.doses.clone();
                    p.std_replicates = b.replicates.unwrap_or(2);
                }
                _ => p.unused = n,
            }
        }
        Some(p)
    }

    /// Build a layout from a profile. Unit, method, analyte and species come from `base`.
    pub fn from_profile(p: &Profile, base: &Layout) -> Layout {
        let mut blocks = Vec::new();
        let mut push = |role: &str, count: usize| {
            if count > 0 {
                blocks.push(Block {
                    role: role.into(),
                    count: Some(count),
                    doses: Vec::new(),
                    replicates: None,
                });
            }
        };
        push("total", p.total);
        push("nsb", p.nsb);
        push("b0", p.b0);
        if !p.doses.is_empty() {
            blocks.push(Block {
                role: "standard".into(),
                count: None,
                doses: p.doses.clone(),
                replicates: Some(p.std_replicates.max(1)),
            });
        }
        if p.unused > 0 {
            blocks.push(Block {
                role: "unused".into(),
                count: Some(p.unused),
                doses: Vec::new(),
                replicates: None,
            });
        }
        Layout {
            name: p.name.trim().to_string(),
            method: base.method.clone(),
            analyte: base.analyte.clone(),
            species: base.species.clone(),
            unit: base.unit.clone(),
            sample_replicates: p.sample_replicates.max(1),
            trailing_blanks: 0,
            trailing_role: blank(),
            detect_empty: true,
            blocks,
        }
    }

    /// File name for a user template: the name reduced to `[a-z0-9-]`.
    pub fn file_name(&self) -> String {
        let mut s = String::new();
        for c in self.name.trim().to_lowercase().chars() {
            match c {
                'a'..='z' | '0'..='9' => s.push(c),
                'ą' => s.push('a'),
                'ć' => s.push('c'),
                'ę' => s.push('e'),
                'ł' => s.push('l'),
                'ń' => s.push('n'),
                'ó' => s.push('o'),
                'ś' => s.push('s'),
                'ź' | 'ż' => s.push('z'),
                _ if !s.ends_with('-') && !s.is_empty() => s.push('-'),
                _ => {}
            }
        }
        let s = s.trim_end_matches('-');
        format!("{}.toml", if s.is_empty() { "profile" } else { s })
    }

    pub fn from_toml(s: &str) -> Result<Layout, IoError> {
        let l: Layout = toml::from_str(s).map_err(|e| IoError::Serde(e.to_string()))?;
        for b in &l.blocks {
            if Role::parse(&b.role).is_none() {
                return Err(IoError::Serde(format!("unknown role '{}'", b.role)));
            }
        }
        Ok(l)
    }

    pub fn to_toml(&self) -> Result<String, IoError> {
        toml::to_string_pretty(self).map_err(|e| IoError::Serde(e.to_string()))
    }

    /// Expand blocks to `(role, dose)` per position from the first tube.
    fn expand(&self) -> Vec<(Role, Option<f64>)> {
        let mut out = Vec::new();
        for b in &self.blocks {
            let role = Role::parse(&b.role).unwrap_or(Role::Unused);
            if role == Role::Standard {
                let rep = b.replicates.unwrap_or(2).max(1);
                for d in &b.doses {
                    for _ in 0..rep {
                        out.push((role, Some(*d)));
                    }
                }
            } else {
                for _ in 0..b.count.unwrap_or(1) {
                    out.push((role, None));
                }
            }
        }
        out
    }

    /// Assign roles/doses to the assay tubes (in their order), keep exclusions, regroup samples.
    pub fn apply(&self, assay: &mut Assay) {
        let head = self.expand();
        let n = assay.tubes.len();
        let blanks_from = n
            .saturating_sub(self.trailing_blanks)
            .max(head.len().min(n));
        for (i, t) in assay.tubes.iter_mut().enumerate() {
            let (role, dose) = if let Some(rd) = head.get(i) {
                *rd
            } else if i >= blanks_from {
                (
                    Role::parse(&self.trailing_role).unwrap_or(Role::Blank),
                    None,
                )
            } else {
                (Role::Sample, None)
            };
            t.role = role;
            t.dose = dose;
        }
        assay.meta.layout = self.name.clone();
        if !self.unit.is_empty() {
            assay.meta.unit = self.unit.clone();
        }
        for (dst, src) in [
            (&mut assay.meta.method, &self.method),
            (&mut assay.meta.analyte, &self.analyte),
            (&mut assay.meta.species, &self.species),
        ] {
            if dst.is_empty() {
                *dst = src.clone();
            }
        }
        if self.detect_empty {
            assay.mark_empty_tail();
        }
        assay.regroup_samples(self.sample_replicates);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beta_core::Tube;

    #[test]
    fn builtin_parse() {
        let b = builtin();
        assert_eq!(b.len(), 4);
        assert_eq!(b[0].expand().len(), 24);
        // Profile 1: 2 + 2 + 2 + 14; profile 2: 3 + 2 + 2 + 14.
        assert_eq!(b[1].expand().len(), 20);
        assert_eq!(b[2].expand().len(), 21);
        assert_eq!(b[2].sample_replicates, 3);
    }

    #[test]
    fn profile_roundtrip() {
        for l in builtin() {
            let p = l.to_profile().expect("builtin layouts are simple");
            let back = Layout::from_profile(&p, &l);
            assert_eq!(back.expand(), l.expand(), "{}", l.name);
            assert_eq!(back.sample_replicates, l.sample_replicates);
        }
        let k = builtin()[0].to_profile().unwrap();
        assert_eq!((k.total, k.nsb, k.b0, k.unused), (2, 3, 3, 2));
        assert_eq!(k.doses, vec![1.25, 2.5, 5.0, 10.0, 20.0, 40.0, 80.0]);
    }

    #[test]
    fn saved_profile_reloads_identically() {
        let base = builtin()[0].clone();
        let p = Profile {
            name: "Mój profil".into(),
            total: 3,
            nsb: 2,
            b0: 2,
            doses: vec![0.5, 1.0, 2.0],
            std_replicates: 3,
            unused: 0,
            sample_replicates: 3,
        };
        let l = Layout::from_profile(&p, &base);
        let back = Layout::from_toml(&l.to_toml().unwrap()).unwrap();
        assert_eq!(back, l);
        assert_eq!(back.to_profile().unwrap(), p);
        assert_eq!(back.unit, base.unit);
    }

    #[test]
    fn custom_order_is_not_a_profile() {
        // A16_347 style: T, NSB×3, T.
        let l = Layout::from_toml(
            "name = \"x\"\n[[block]]\nrole = \"total\"\n[[block]]\nrole = \"nsb\"\ncount = 3\n[[block]]\nrole = \"total\"\n",
        )
        .unwrap();
        assert!(l.to_profile().is_none());
    }

    #[test]
    fn file_names() {
        let mut l = builtin()[1].clone();
        assert_eq!(l.file_name(), "profil-1-2t-2nsb-2b0-proby-2.toml");
        l.name = "  Łódź / test ".into();
        assert_eq!(l.file_name(), "lodz-test.toml");
        l.name = "///".into();
        assert_eq!(l.file_name(), "profile.toml");
    }

    #[test]
    fn short_file_does_not_panic() {
        let mut a = Assay {
            tubes: (1..=5)
                .map(|i| Tube {
                    index: i,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        builtin()[0].apply(&mut a);
        assert_eq!(a.tubes[4].role, Role::Nsb);
        assert!(a.samples.is_empty());
    }
}
