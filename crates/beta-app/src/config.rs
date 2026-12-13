//! Per-user configuration (language, last directory, default QC settings, user templates).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use beta_core::{Lang, Settings};
use beta_io::Layout;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    /// UI language code (`pl`, `en`, or any bundled translation). Empty = Polish.
    pub language: String,
    pub last_dir: Option<PathBuf>,
    /// Defaults applied to newly imported runs.
    pub settings: Settings,
}

pub fn dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("beta-examination"))
}

impl Config {
    pub fn language_code(&self) -> &str {
        if self.language.is_empty() {
            "pl"
        } else {
            &self.language
        }
    }

    /// Language of texts generated in Rust (issues, reports); same catalogue as the UI.
    pub fn lang(&self) -> Lang {
        Lang::from_code(self.language_code())
    }

    pub fn load() -> Config {
        if headless() {
            return Config::default();
        }
        dir()
            .map(|d| d.join("config.toml"))
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if headless() {
            return;
        }
        let Some(d) = dir() else { return };
        let _ = std::fs::create_dir_all(&d);
        if let Ok(s) = toml::to_string_pretty(self) {
            let _ = std::fs::write(d.join("config.toml"), s);
        }
    }
}

/// QC history file (`<config>/qc-history.json`); `None` in screenshot mode, where the
/// history lives only in memory.
pub fn history_path() -> Option<PathBuf> {
    if headless() {
        return None;
    }
    dir().map(|d| d.join("qc-history.json"))
}

/// Screenshot mode neither reads nor writes the user's config, so the
/// screenshots are reproducible and test runs leave no trace.
fn headless() -> bool {
    std::env::var_os("BETA_SCREENSHOT_DIR").is_some()
}

/// Built-in templates followed by user templates from `<config>/templates/*.toml`.
pub fn layouts() -> Vec<Layout> {
    let mut v = beta_io::layout::builtin();
    if let Some(d) = dir().map(|d| d.join("templates"))
        && let Ok(rd) = std::fs::read_dir(d)
    {
        let mut user: Vec<Layout> = rd
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "toml"))
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .filter_map(|s| Layout::from_toml(&s).ok())
            .collect();
        user.sort_by(|a, b| a.name.cmp(&b.name));
        v.extend(user);
    }
    v
}
