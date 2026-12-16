use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Shared configuration between the Rust TSF IME and the WinUI 3 Settings app.
/// Stored at `%LOCALAPPDATA%\CantoInput\config.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CantoConfig {
    /// Number of candidates displayed per page (5..=9).
    pub page_size: usize,
    /// Show Jyutping pronunciation hints beside candidates.
    pub show_jyutping_hint: bool,
    /// Enable full-width Cantonese/Chinese punctuation (，。？！「」).
    pub full_width_punctuation: bool,
    /// Allow fuzzy n/l initial confusion (e.g., `lei` matches `nei` 你).
    pub fuzzy_n_l: bool,
    /// Allow fuzzy ng/zero initial confusion (e.g., `o` matches `ngo` 我).
    pub fuzzy_ng_zero: bool,
    /// Allow fuzzy gw/g and kw/k initials.
    pub fuzzy_gw_g: bool,
    /// Allow fuzzy -n/-ng and -t/-k codas.
    pub fuzzy_final_n_ng: bool,
    /// Allow Shift tap to toggle Cantonese (廣) / English (英) mode.
    pub shift_toggle_mode: bool,
    /// Automatically detect English words in Cantonese mode so you can type English normally.
    pub smart_english: bool,
    /// Learn user word selection frequency.
    pub enable_user_learning: bool,
    /// Candidate popup orientation: "horizontal" (Windows 11 default) or "vertical".
    pub candidate_orientation: String,
    /// Theme override: "system", "light", or "dark".
    pub theme: String,
    /// Font size in DIPs for candidate popup (12..=24).
    pub font_size: u32,
    /// Automatically check for updates on Settings launch.
    pub auto_check_updates: bool,
}

impl Default for CantoConfig {
    fn default() -> Self {
        Self {
            page_size: 5,
            show_jyutping_hint: true,
            full_width_punctuation: true,
            fuzzy_n_l: true,
            fuzzy_ng_zero: true,
            fuzzy_gw_g: false,
            fuzzy_final_n_ng: false,
            shift_toggle_mode: true,
            smart_english: true,
            enable_user_learning: true,
            candidate_orientation: "horizontal".to_string(),
            theme: "system".to_string(),
            font_size: 15,
            auto_check_updates: true,
        }
    }
}

impl CantoConfig {
    pub fn default_dir() -> PathBuf {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local_app_data).join("CantoInput");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".config").join("CantoInput");
        }
        PathBuf::from(".").join("CantoInput")
    }

    pub fn default_path() -> PathBuf {
        Self::default_dir().join("config.json")
    }

    pub fn load_from(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(path, json)
    }

    pub fn file_mtime(path: &Path) -> Option<SystemTime> {
        std::fs::metadata(path).ok()?.modified().ok()
    }
}
