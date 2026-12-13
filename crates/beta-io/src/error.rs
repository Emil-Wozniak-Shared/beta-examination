use std::fmt;

#[derive(Debug)]
pub enum IoError {
    Io(std::io::Error),
    /// The file is not in the expected format.
    Format(String),
    /// A detector normalization run, not assay data.
    NormalizationRun(String),
    /// Project / template (de)serialization failed.
    Serde(String),
    /// Project written by a newer version of the app.
    UnsupportedVersion(u32),
    Export(String),
    /// A calibration curve cannot be reused (it was modified or is unusable).
    ReuseRefused(String),
}

impl fmt::Display for IoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IoError::Io(e) => write!(f, "I/O error: {e}"),
            IoError::Format(m) => write!(f, "Unrecognised file format: {m}"),
            IoError::NormalizationRun(n) => write!(
                f,
                "This is a detector normalization run ({n}), not assay results. Open an assay file (Unk_… tubes)."
            ),
            IoError::Serde(m) => write!(f, "Invalid file content: {m}"),
            IoError::UnsupportedVersion(v) => {
                write!(
                    f,
                    "Project schema version {v} is newer than this application supports"
                )
            }
            IoError::Export(m) => write!(f, "Export failed: {m}"),
            IoError::ReuseRefused(m) => write!(f, "Curve cannot be reused: {m}"),
        }
    }
}

impl std::error::Error for IoError {}

impl From<std::io::Error> for IoError {
    fn from(e: std::io::Error) -> Self {
        IoError::Io(e)
    }
}
