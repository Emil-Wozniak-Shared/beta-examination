//! Project files (`*.beta.json`): raw counter file + assay inputs. Results are never stored;
//! they are recomputed on load so a project always reflects the current calculation logic.

use std::path::Path;

use serde::{Deserialize, Serialize};

use beta_core::Assay;

use crate::error::IoError;

pub const SCHEMA_VERSION: u32 = 1;
pub const EXTENSION: &str = "beta.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub schema_version: u32,
    pub app_version: String,
    /// Original counter file name.
    pub source_file_name: String,
    /// Verbatim content of the counter file (provenance).
    pub raw_file: String,
    pub assay: Assay,
}

impl Project {
    pub fn new(
        source_file_name: impl Into<String>,
        raw_file: impl Into<String>,
        assay: Assay,
    ) -> Self {
        Project {
            schema_version: SCHEMA_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            source_file_name: source_file_name.into(),
            raw_file: raw_file.into(),
            assay,
        }
    }

    pub fn to_json(&self) -> Result<String, IoError> {
        serde_json::to_string_pretty(self).map_err(|e| IoError::Serde(e.to_string()))
    }

    pub fn from_json(s: &str) -> Result<Project, IoError> {
        #[derive(Deserialize)]
        struct Probe {
            schema_version: u32,
        }
        let probe: Probe = serde_json::from_str(s).map_err(|e| IoError::Serde(e.to_string()))?;
        if probe.schema_version > SCHEMA_VERSION {
            return Err(IoError::UnsupportedVersion(probe.schema_version));
        }
        serde_json::from_str(s).map_err(|e| IoError::Serde(e.to_string()))
    }

    pub fn save(&self, path: &Path) -> Result<(), IoError> {
        // Write to a temp file first so a crash never leaves a truncated project.
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.to_json()?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Project, IoError> {
        Project::from_json(&std::fs::read_to_string(path)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_version_check() {
        let p = Project::new("a.txt", "raw", Assay::default());
        let s = p.to_json().unwrap();
        assert_eq!(Project::from_json(&s).unwrap(), p);
        let newer = s.replace("\"schema_version\": 1", "\"schema_version\": 99");
        assert!(matches!(
            Project::from_json(&newer),
            Err(IoError::UnsupportedVersion(99))
        ));
    }
}
