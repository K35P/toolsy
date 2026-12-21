use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use tauri::{window::Color, AppHandle, Manager, Theme};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// "system" or a language of the interface.
    pub language: String,
    pub output_path: String,
    /// "system", "light" or "dark".
    pub theme: String,
    pub side_panel_collapsed: bool,
    /// Look for a new version when the app starts, and once a day.
    pub check_updates: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "system".into(),
            output_path: String::new(),
            theme: "system".into(),
            side_panel_collapsed: false,
            check_updates: true,
        }
    }
}

#[derive(Default)]
pub struct SettingsStore(pub AppSettings);

/// A damaged settings file must not block the app: fall back to the defaults.
fn parse_settings(json: &str) -> AppSettings {
    serde_json::from_str(json).unwrap_or_else(|error| {
        eprintln!("Damaged settings, using the defaults: {error}");
        AppSettings::default()
    })
}

impl SettingsStore {
    fn path(app: &AppHandle) -> Result<PathBuf, String> {
        app.path()
            .app_data_dir()
            .map(|p| p.join("settings.json"))
            .map_err(|e| e.to_string())
    }

    pub fn load(&mut self, app: &AppHandle) -> Result<(), String> {
        let path = Self::path(app)?;
        match fs::read_to_string(&path) {
            Ok(json) => self.0 = parse_settings(&json),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if let Some(config_dir) = dirs::config_dir() {
                    let legacy_path = config_dir.join("Toolsy").join("settings.json");
                    if let Ok(json) = fs::read_to_string(legacy_path) {
                        self.0 = parse_settings(&json);
                        self.save(app)?;
                    }
                }
            }
            Err(e) => return Err(format!("settingsUnavailable: {e}")),
        }
        Ok(())
    }

    pub fn save(&self, app: &AppHandle) -> Result<(), String> {
        let path = Self::path(app)?;
        let parent = path.parent().ok_or("settingsUnavailable")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let json = serde_json::to_vec_pretty(&self.0).map_err(|e| e.to_string())?;
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, json).map_err(|e| e.to_string())?;
        if path.exists() {
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        fs::rename(temp, path).map_err(|e| e.to_string())
    }
}

/// Title bar, dialogs and window background. The page has its own colors.
pub fn apply_theme(app: &AppHandle, theme: &str) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let theme = match theme {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    };
    let background = match window.set_theme(theme).and_then(|_| window.theme()) {
        Ok(Theme::Dark) => Color(0x12, 0x13, 0x18, 0xff),
        _ => Color(0xf1, 0xf1, 0xf5, 0xff),
    };
    if let Err(error) = window.set_background_color(Some(background)) {
        eprintln!("{error}");
    }
}

#[cfg(test)]
mod tests {
    use super::parse_settings;

    #[test]
    fn damaged_settings_fall_back_to_defaults() {
        for json in ["", "{ not json", r#"{"sidePanelCollapsed": "wrong type"}"#] {
            let settings = parse_settings(json);
            assert_eq!(settings.language, "system");
            assert_eq!(settings.output_path, "");
            assert!(!settings.side_panel_collapsed);
        }
    }

    #[test]
    fn valid_settings_are_kept_and_missing_fields_use_defaults() {
        let settings = parse_settings(r#"{"language": "en", "outputPath": "/tmp/out"}"#);
        assert_eq!(settings.language, "en");
        assert_eq!(settings.output_path, "/tmp/out");
        assert_eq!(settings.theme, "system");
        assert!(settings.check_updates);
    }
}
