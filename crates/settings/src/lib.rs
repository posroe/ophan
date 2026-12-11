//! Persisted preferences: theme, refresh rate, default view, and optimizer options.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use ophan_core::paths;
use ophan_memory::{AutoOptimizeConfig, OptimizeOptions};
use ophan_telemetry::ProcessViewMode;
use ophan_ui::styles::motion::RefreshRate;

pub mod host;
pub mod view;

pub use host::SettingsHost;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub is_dark: bool,
    pub refresh_rate: RefreshRate,
    pub default_view_mode: ProcessViewMode,
    pub show_footer_telemetry: bool,
    pub opt_options: OptimizeOptions,
    pub auto_opt: AutoOptimizeConfig,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            is_dark: true,
            refresh_rate: RefreshRate::Normal1s,
            default_view_mode: ProcessViewMode::Tree,
            show_footer_telemetry: true,
            opt_options: OptimizeOptions::default(),
            auto_opt: AutoOptimizeConfig::default(),
        }
    }
}

pub fn settings_file_path() -> Option<PathBuf> {
    paths::data_dir().map(|dir| dir.join("settings.json"))
}

impl AppSettings {
    pub fn from_json_str(raw: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str::<Self>(raw)
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn load() -> Self {
        let Some(path) = settings_file_path() else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        Self::from_json_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        let path =
            settings_file_path().ok_or_else(|| "Data directory is not available".to_string())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create settings directory: {e}"))?;
        }
        let json = self
            .to_json_pretty()
            .map_err(|e| format!("Failed to serialize settings: {e}"))?;
        std::fs::write(&path, json).map_err(|e| format!("Failed to write settings file: {e}"))?;
        Ok(path)
    }
}
