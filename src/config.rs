use crate::themes::AccentTheme;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ZoomMode {
    #[default]
    FitWidth,
    FitPage,
    Custom,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub dark_mode: bool,
    pub accent_theme: AccentTheme,
    pub auto_update: bool,
    pub continuous_scroll: bool,
    pub show_sidebar: bool,
    pub default_zoom_mode: ZoomMode,
    pub default_zoom_factor: f32,
    pub github_repo: String,
    pub recent_files: Vec<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_mode: false, // Tema Claro como padrão
            accent_theme: AccentTheme::Blue,
            auto_update: true, // Auto-atualização ativada por padrão
            continuous_scroll: true,
            show_sidebar: true,
            default_zoom_mode: ZoomMode::FitWidth,
            default_zoom_factor: 1.0,
            github_repo: "RodrigoSilvaston/RustReader".to_string(),
            recent_files: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        ProjectDirs::from("org", "rustreader", "RustReader")
            .map(|dirs| dirs.config_dir().join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn push_recent(&mut self, path: PathBuf) {
        self.recent_files.retain(|p| p != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(10);
        self.save();
    }
}
