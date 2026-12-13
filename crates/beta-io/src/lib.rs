//! File formats for Beta Examination: MicroBeta parser, layout templates, project files
//! and exports (CSV, XLSX, HTML report).

pub mod chart;
pub mod error;
pub mod export;
pub mod history;
pub mod layout;
pub mod microbeta;
pub mod project;
pub mod reference;
pub mod text;

pub use error::IoError;
pub use layout::Layout;
pub use project::Project;

use std::path::Path;

/// Read a counter result file and convert it to an assay (all tubes as samples).
pub fn import_run(path: &Path) -> Result<(microbeta::RunFile, String), IoError> {
    let bytes = std::fs::read(path)?;
    // Counter files are ASCII; be lenient with stray Windows-1250 bytes.
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let rf = microbeta::parse(&text, &name)?;
    Ok((rf, text))
}
